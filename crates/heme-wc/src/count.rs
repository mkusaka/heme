//! Counting over byte chunks. A chunk never ends inside a UTF-8 sequence that could still be
//! completed (see [`incomplete_tail`]), so only the open word and the column cross chunks.
use crate::simd::Block;
use crate::width_table::WIDTHS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    /// `C` locale: every byte is a character.
    Single,
    Utf8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wants {
    pub lines: bool,
    pub words: bool,
    pub chars: bool,
    pub bytes: bool,
    pub max_line: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    pub bytes: u64,
    pub max_line: u64,
    in_word: bool,
    column: u64,
}

impl Counts {
    /// What the size of a file answers without reading it.
    pub fn from_size(len: u64, enc: Encoding) -> Counts {
        Counts {
            bytes: len,
            chars: if enc == Encoding::Single { len } else { 0 },
            ..Counts::default()
        }
    }
    pub fn add(&mut self, o: &Counts) {
        self.lines += o.lines;
        self.words += o.words;
        self.chars += o.chars;
        self.bytes = self.bytes.saturating_add(o.bytes);
        self.max_line = self.max_line.max(o.max_line);
    }
    /// The last line counts even without a newline.
    pub fn finish(&mut self) {
        self.max_line = self.max_line.max(self.column);
    }
}

/// Bytes of the sequence a lead byte opens, and the range its second byte must be in.
/// glibc's `mbrtowc` also accepts values above U+10FFFF, up to 31 bits, so Linux does too.
#[inline]
fn lead(b: u8) -> Option<(usize, u8, u8)> {
    const GLIBC: bool = cfg!(target_os = "linux");
    Some(match b {
        0xC2..=0xDF => (2, 0x80, 0xBF),
        0xE0 => (3, 0xA0, 0xBF),
        0xED => (3, 0x80, 0x9F),
        0xE1..=0xEF => (3, 0x80, 0xBF),
        0xF0 => (4, 0x90, 0xBF),
        0xF4 if !GLIBC => (4, 0x80, 0x8F),
        0xF1..=0xF4 => (4, 0x80, 0xBF),
        0xF5..=0xF7 if GLIBC => (4, 0x80, 0xBF),
        0xF8 if GLIBC => (5, 0x88, 0xBF),
        0xF9..=0xFB if GLIBC => (5, 0x80, 0xBF),
        0xFC if GLIBC => (6, 0x84, 0xBF),
        0xFD if GLIBC => (6, 0x80, 0xBF),
        _ => return None,
    })
}

enum Decoded {
    Scalar(u32, usize),
    /// Bytes to skip: one encoding error.
    Bad(usize),
    /// The input ends inside a sequence that was valid so far.
    Partial,
}

#[inline]
fn decode(d: &[u8]) -> Decoded {
    let b = d[0];
    if b < 0x80 {
        return Decoded::Scalar(u32::from(b), 1);
    }
    let Some((len, lo, hi)) = lead(b) else {
        return Decoded::Bad(1);
    };
    let mut cp = u32::from(b) & (0x7F >> len);
    for i in 1..len {
        let Some(&c) = d.get(i) else {
            return Decoded::Partial;
        };
        let (lo, hi) = if i == 1 { (lo, hi) } else { (0x80, 0xBF) };
        if !(lo..=hi).contains(&c) {
            return Decoded::Bad(i);
        }
        cp = cp << 6 | u32::from(c & 0x3F);
    }
    Decoded::Scalar(cp, len)
}

/// How many bytes at the end of `d` open a sequence that more input could complete.
pub fn incomplete_tail(d: &[u8]) -> usize {
    for back in 1..=d.len().min(5) {
        let at = d.len() - back;
        if d[at] & 0xC0 != 0x80 {
            return match decode(&d[at..]) {
                Decoded::Partial => back,
                _ => 0,
            };
        }
    }
    0
}

/// Display columns of `cp` as glibc's `wcwidth` gives them, from the table of the pinned Blood
/// version.
pub fn width(cp: u32) -> u64 {
    if cp < 0x80 {
        return u64::from((0x20..0x7F).contains(&cp));
    }
    if cp > 0x10FFFF {
        return 0;
    }
    let i = WIDTHS.partition_point(|r| r.1 < cp);
    match WIDTHS.get(i) {
        Some(&(first, _, w)) if first <= cp => u64::from(w),
        _ => 1,
    }
}

/// Widths of the scalars below U+20000, expanded once so that `-L` does no search per character.
pub struct Widths(Vec<u8>);

impl Widths {
    /// For runs that never ask for a width.
    pub fn empty() -> Widths {
        Widths(Vec::new())
    }
    pub fn new() -> Widths {
        let mut t = vec![1u8; 0x20000];
        for (cp, w) in t.iter_mut().enumerate().take(0x80) {
            *w = width(cp as u32) as u8;
        }
        for &(a, b, w) in WIDTHS {
            if a < 0x20000 {
                t[a as usize..=(b as usize).min(0x1FFFF)].fill(w);
            }
        }
        Widths(t)
    }
    #[inline]
    fn get(&self, cp: u32) -> u64 {
        self.0
            .get(cp as usize)
            .map_or_else(|| width(cp), |w| u64::from(*w))
    }
}

/// Adds one chunk.
pub fn scan(c: &mut Counts, d: &[u8], w: Wants, enc: Encoding, widths: &Widths) {
    c.bytes += d.len() as u64;
    if w.words {
        lines_and_words(c, d, enc);
    } else if w.lines {
        c.lines += memchr::memchr_iter(b'\n', d).count() as u64;
    }
    if w.chars {
        c.chars += match enc {
            Encoding::Single => d.len() as u64,
            Encoding::Utf8 => utf8_chars(d),
        };
    }
    if w.max_line {
        max_line(c, d, enc, widths);
    }
}

/// Length of the non-ASCII white space at the start of `d`, or 0. These are glibc's `iswspace`
/// scalars and the no-break spaces GNU `wc` adds: U+00A0, U+1680, U+2000..U+200A, U+2028,
/// U+2029, U+202F, U+205F, U+2060 and U+3000.
fn wide_space(d: &[u8]) -> usize {
    match d {
        [0xC2, 0xA0, ..] => 2,
        [0xE1, 0x9A, 0x80, ..]
        | [0xE2, 0x80, 0x80..=0x8A | 0xA8 | 0xA9 | 0xAF, ..]
        | [0xE2, 0x81, 0x9F | 0xA0, ..]
        | [0xE3, 0x80, 0x80, ..] => 3,
        _ => 0,
    }
}

/// A word is a run of bytes outside white space. Bytes that do not decode are word bytes too, and
/// the lead byte of a white-space scalar always starts a fresh sequence, so no decoding is needed.
fn lines_and_words(c: &mut Counts, d: &[u8], enc: Encoding) {
    let (blocks, tail) = d.as_chunks::<64>();
    let mut prev_word = u64::from(c.in_word);
    // White-space bytes of a scalar that began in the previous block.
    let mut spill = 0u64;
    let mut at = 0;
    let mut one = |b: &[u8; 64], at: usize, len: u32| {
        let v = Block::load(b);
        let newlines = v.range(b'\n', b'\n').mask();
        let mut space = v.range(9, 13).or(v.range(b' ', b' '));
        let mut wide = 0u64;
        if enc == Encoding::Single {
            space = space.or(v.range(0xA0, 0xA0));
        } else {
            wide = v.range(0xC2, 0xC2).or(v.range(0xE1, 0xE3)).mask();
        }
        let mut space = space.mask() | spill;
        spill = 0;
        while wide != 0 {
            let i = wide.trailing_zeros();
            wide &= wide - 1;
            let n = wide_space(&d[at + i as usize..]) as u32;
            let run = u128::from((1u64 << n) - 1) << i;
            space |= run as u64;
            spill |= (run >> 64) as u64;
        }
        let word = !space & (u64::MAX >> (64 - len));
        c.lines += u64::from(newlines.count_ones());
        c.words += u64::from((word & !(word << 1 | prev_word)).count_ones());
        prev_word = word >> (len - 1);
    };
    for b in blocks {
        one(b, at, 64);
        at += 64;
    }
    if !tail.is_empty() {
        let mut b = [0u8; 64];
        b[..tail.len()].copy_from_slice(tail);
        one(&b, at, tail.len() as u32);
    }
    c.in_word = prev_word != 0;
}

fn utf8_chars(d: &[u8]) -> u64 {
    // Small enough that the validation and the count share the L1 cache.
    const SPAN: usize = 16 * 1024;
    let (mut at, mut n) = (0, 0);
    while at < d.len() {
        let mut end = (at + SPAN).min(d.len());
        if end < d.len() {
            // End before a sequence start. Longer continuation runs are errors wherever cut.
            for _ in 0..6 {
                if d[end] & 0xC0 != 0x80 {
                    break;
                }
                end -= 1;
            }
        }
        let span = &d[at..end];
        if simdutf8::basic::from_utf8(span).is_ok() {
            for part in span.chunks(255) {
                n += u64::from(
                    part.iter()
                        .map(|b| u8::from((*b as i8) >= -0x40))
                        .fold(0u8, u8::wrapping_add),
                );
            }
        } else {
            let mut i = 0;
            while i < span.len() {
                i += match decode(&span[i..]) {
                    Decoded::Scalar(_, len) => {
                        n += 1;
                        len
                    }
                    Decoded::Bad(len) => len,
                    Decoded::Partial => break,
                };
            }
        }
        at = end;
    }
    n
}

/// Newline, carriage return and form feed end a line; a tab moves to the next multiple of eight.
fn max_line(c: &mut Counts, d: &[u8], enc: Encoding, widths: &Widths) {
    let (mut col, mut max) = (c.column, c.max_line);
    let mut i = 0;
    while i < d.len() {
        if let Some(b) = d[i..].first_chunk::<64>() {
            let v = Block::load(b);
            if enc == Encoding::Single || v.range(0x80, 0xFF).mask() == 0 {
                let printable = v.range(0x20, 0x7E).mask();
                let tabs = v.range(b'\t', b'\t').mask();
                let mut stops = v.range(12, 13).or(v.range(b'\n', b'\n')).mask() | tabs;
                let mut left = printable;
                while stops != 0 {
                    let low = stops & stops.wrapping_neg();
                    col += u64::from((left & (low - 1)).count_ones());
                    left &= !(low - 1);
                    if tabs & low != 0 {
                        col = (col | 7) + 1;
                    } else {
                        max = max.max(col);
                        col = 0;
                    }
                    stops ^= low;
                }
                col += u64::from(left.count_ones());
                i += 64;
                continue;
            }
        }
        let end = (i + 64).min(d.len());
        while i < end {
            let b = d[i];
            match b {
                b'\n' | b'\r' | 12 => {
                    max = max.max(col);
                    col = 0;
                    i += 1;
                }
                b'\t' => {
                    col = (col | 7) + 1;
                    i += 1;
                }
                _ if b < 0x80 || enc == Encoding::Single => {
                    col += u64::from((0x20..0x7F).contains(&b));
                    i += 1;
                }
                _ => match decode(&d[i..]) {
                    Decoded::Scalar(cp, len) => {
                        col += widths.get(cp);
                        i += len;
                    }
                    Decoded::Bad(len) => i += len,
                    Decoded::Partial => i = d.len(),
                },
            }
        }
    }
    (c.column, c.max_line) = (col, max);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Wants = Wants {
        lines: true,
        words: true,
        chars: true,
        bytes: true,
        max_line: true,
    };

    /// One scalar at a time, straight from the definitions.
    fn reference(d: &[u8], enc: Encoding) -> Counts {
        let mut c = Counts {
            bytes: d.len() as u64,
            ..Counts::default()
        };
        let mut i = 0;
        while i < d.len() {
            let (cp, len) = match enc {
                Encoding::Single => (Some(u32::from(d[i])), 1),
                Encoding::Utf8 => match decode(&d[i..]) {
                    Decoded::Scalar(cp, len) => (Some(cp), len),
                    Decoded::Bad(len) => (None, len),
                    Decoded::Partial => (None, d.len() - i),
                },
            };
            i += len;
            c.chars += u64::from(cp.is_some());
            let space = match cp {
                Some(9..=13 | 32 | 0xA0) => true,
                Some(cp) if enc == Encoding::Utf8 => matches!(
                    cp,
                    0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x2060 | 0x3000
                ),
                _ => false,
            };
            c.words += u64::from(!space && !c.in_word);
            c.in_word = !space;
            match cp {
                Some(10 | 12 | 13) => {
                    c.lines += u64::from(cp == Some(10));
                    c.max_line = c.max_line.max(c.column);
                    c.column = 0;
                }
                Some(9) => c.column = (c.column / 8 + 1) * 8,
                Some(cp) if enc == Encoding::Utf8 || cp < 0x80 => c.column += width(cp),
                _ => {}
            }
        }
        c.finish();
        c
    }

    fn chunked(d: &[u8], size: usize, enc: Encoding, widths: &Widths) -> Counts {
        let mut c = Counts::default();
        let mut buf = Vec::new();
        for part in d.chunks(size) {
            buf.extend_from_slice(part);
            let keep = match enc {
                Encoding::Utf8 => incomplete_tail(&buf),
                Encoding::Single => 0,
            };
            let cut = buf.len() - keep;
            scan(&mut c, &buf[..cut], ALL, enc, widths);
            buf.drain(..cut);
        }
        scan(&mut c, &buf, ALL, enc, widths);
        c.finish();
        c
    }

    #[test]
    fn agrees_with_the_scalar_reference_across_chunk_sizes() {
        let widths = Widths::new();
        let pieces: &[&[u8]] = &[
            b"a",
            b"word ",
            b"\n",
            b"\t",
            b"\r\n",
            b"\x0c",
            b"\x0b",
            b"\0",
            b"\x7f",
            "é".as_bytes(),
            "漢字".as_bytes(),
            "🙂".as_bytes(),
            "\u{a0}".as_bytes(),
            "\u{2003}".as_bytes(),
            "\u{2028}".as_bytes(),
            "\u{2060}".as_bytes(),
            "\u{3000}".as_bytes(),
            "e\u{301}".as_bytes(),
            "\u{200b}".as_bytes(),
            b"\xe2\x80",
            b"\xf0\x9f",
            b"\xc2",
            b"\xff",
            b"\x80",
            b"\xe0\x80",
            b"\xed\xa0\x80",
            b"\xf4\x90\x80\x80",
            b"\xf8\x88\x80\x80\x80",
            b"\xa0",
            b"plain ascii text that is long ",
        ];
        let mut seed = 1u64;
        let mut rnd = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for _ in 0..1500 {
            let mut d = Vec::new();
            for _ in 0..rnd(60) {
                d.extend_from_slice(pieces[rnd(pieces.len())]);
            }
            for enc in [Encoding::Single, Encoding::Utf8] {
                let mut want = reference(&d, enc);
                for size in [1, 3, 64, 65, 1000] {
                    let got = chunked(&d, size, enc, &widths);
                    want.in_word = got.in_word;
                    want.column = got.column;
                    assert_eq!(got, want, "{enc:?} {size} {d:?}");
                }
            }
        }
    }

    #[test]
    fn long_invalid_input_spans_validation_blocks() {
        let mut d = "漢é🙂 x".repeat(9000).into_bytes();
        for at in [100, 16383, 16384, 16385, 40000] {
            d[at] = 0xFF;
        }
        assert_eq!(utf8_chars(&d), reference(&d, Encoding::Utf8).chars);
    }

    #[test]
    fn width_table_is_sorted_and_expanded_correctly() {
        assert!(WIDTHS.windows(2).all(|w| w[0].1 < w[1].0));
        let t = Widths::new();
        for cp in 0..0x20000 {
            assert_eq!(t.get(cp), width(cp), "{cp:x}");
        }
    }
}
