//! The scans against the definitions, one scalar at a time.
use super::*;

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

/// One scalar at a time, straight from the definitions.
fn reference(d: &[u8], enc: Encoding) -> Counts {
    let mut c = Counts::new(enc);
    c.bytes = d.len() as u64;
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
            Some(cp) if enc == Encoding::Utf8 || cp < 0x80 => c.column += char_width(cp),
            _ => {}
        }
    }
    c.max_line = c.max_line.max(c.column);
    c
}

/// Counts `d` in chunks of `size`: lines, words, characters, bytes, longest line.
fn chunked(d: &[u8], size: usize, enc: Encoding, w: Wants) -> [u64; 5] {
    let mut c = Counts::new(enc);
    for part in d.chunks(size) {
        c.scan(part, w);
    }
    c.finish(w);
    [c.lines, c.words, c.chars, c.bytes, c.max_line]
}

#[test]
fn agrees_with_the_scalar_reference_across_chunk_sizes() {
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
    for round in 0..400 {
        let mut d = Vec::new();
        for _ in 0..rnd(if round % 4 == 0 { 600 } else { 60 }) {
            d.extend_from_slice(pieces[rnd(pieces.len())]);
        }
        for enc in [Encoding::Single, Encoding::Utf8] {
            let want = reference(&d, enc);
            for size in [1, 3, 64, 65, 200, 1000, 100_000] {
                for bits in 1..16 {
                    let w = Wants {
                        lines: bits & 1 != 0,
                        words: bits & 2 != 0,
                        chars: bits & 4 != 0,
                        bytes: true,
                        max_line: bits & 8 != 0,
                    };
                    let got = chunked(&d, size, enc, w);
                    let want = [
                        u64::from(w.lines) * want.lines,
                        u64::from(w.words) * want.words,
                        u64::from(w.chars) * want.chars,
                        want.bytes,
                        u64::from(w.max_line) * want.max_line,
                    ];
                    assert_eq!(got, want, "{enc:?} {size} {w:?} {d:?}");
                }
            }
        }
    }
}

#[test]
fn long_text_with_errors_spans_checked_blocks() {
    let text = ["漢é🙂 x", "ab\t漢", "é\n", "\u{3000}ｱ\u{301}한 "].concat();
    let mut d = text.repeat(9000).into_bytes();
    let all = Wants {
        chars: true,
        max_line: true,
        ..Wants::STANDARD
    };
    for round in 0..2 {
        let want = reference(&d, Encoding::Utf8);
        let want = [
            want.lines,
            want.words,
            want.chars,
            want.bytes,
            want.max_line,
        ];
        for size in [4096, 65_536, 262_144] {
            assert_eq!(
                chunked(&d, size, Encoding::Utf8, all),
                want,
                "{round} {size}"
            );
        }
        for at in [100, 16383, 16384, 16385, 40000, 40001, 40003, 90000] {
            d[at] = 0xff;
        }
    }
}

#[test]
fn every_scalar_has_the_width_of_the_table() {
    // Each scalar on a line of its own, so that every one is the longest once.
    let only = Wants {
        max_line: true,
        ..Wants::default()
    };
    for base in (0x80..0x11_0000u32).step_by(64) {
        let chars: String = (base..base + 64).filter_map(char::from_u32).collect();
        if chars.is_empty() {
            continue;
        }
        let want: u64 = chars.chars().map(|c| char_width(c.into())).sum();
        let d = [&b"\n".repeat(5)[..], chars.repeat(4).as_bytes()].concat();
        let got = chunked(&d, 1 << 20, Encoding::Utf8, only)[4];
        assert_eq!(got, want * 4, "U+{base:04X}");
    }
}
