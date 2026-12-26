//! The longest line (`count/max_line.blood`).
use super::width::{Line, other_leads, uniform_leads};
use super::words::{self, SPAN, START_LOW, ascii_space, check_span, starts, word_starts};
use super::{Counts, Encoding, Wants, line_ends, newlines, printable};
use heme_simd::U8x64;

#[inline(always)]
pub fn scan(c: &mut Counts, d: &[u8], w: Wants) {
    if c.enc == Encoding::Single {
        return scan_single(c, d, w.lines, w.words);
    }
    if w.lines || w.words || w.chars {
        if c.pending.need == 0 && d.is_ascii() {
            if w.chars {
                c.chars = c.chars.saturating_add(d.len() as u64);
            }
            return scan_single(c, d, w.lines, w.words);
        }
        if w.words {
            let mut other = Counts {
                in_word: c.in_word,
                pending: c.pending,
                ..Counts::new(c.enc)
            };
            if w.lines {
                words::scan_utf8::<true>(&mut other, d);
            } else {
                words::scan_utf8::<false>(&mut other, d);
            }
            c.lines = c.lines.saturating_add(other.lines);
            c.words = c.words.saturating_add(other.words);
            c.in_word = other.in_word;
        } else if w.lines {
            c.lines = c.lines.saturating_add(newlines(d));
        }
    }
    scan_utf8(c, d, w.chars);
}

fn line_of(c: &Counts) -> Line {
    Line {
        column: c.column,
        longest: c.max_line,
    }
}

fn set_line(c: &mut Counts, l: Line) {
    c.column = l.column;
    c.max_line = l.longest;
}

/// After this many blocks without a tab the loop for tabs is left.
const NO_TABS: u32 = 16;

/// The loop for ASCII with tabs. It goes on while every byte is printable, a tab or a line end.
#[inline(always)]
fn scan_tabs(d: &[u8], mut at: usize, l: &mut Line) -> usize {
    let mut without = 0;
    while d.len() - at >= 64 && without < NO_TABS {
        let v = U8x64::load(d, at);
        let (ends, tabs) = (line_ends(v), v.eq(b'\t'));
        if !(printable(v) | ends | tabs).all() {
            break;
        }
        let tabs = tabs.bitmask();
        if tabs == 0 {
            l.plain(ends.bitmask());
            without += 1;
        } else {
            l.plain_tabs(ends.bitmask(), tabs);
            without = 0;
        }
        at += 64;
    }
    at
}

/// Where a byte is a character, with lines and words in the same pass.
#[inline(never)]
fn scan_single(c: &mut Counts, d: &[u8], lines: bool, want_words: bool) {
    let mut l = line_of(c);
    let (mut n, mut words, mut before) = (0, 0, u64::from(c.in_word));
    let mut at = 0;
    while d.len() - at >= 64 {
        let v = U8x64::load(d, at);
        let (ends, plain) = (line_ends(v), printable(v));
        if lines {
            n += u64::from(v.eq(b'\n').bitmask().count_ones());
        }
        if want_words {
            words += word_starts(!(ascii_space(v) | v.eq(0xa0)).bitmask(), &mut before);
        }
        at += 64;
        if (plain | ends).all() {
            l.plain(ends.bitmask());
            continue;
        }
        let (one, ends, tabs) = (plain.bitmask(), ends.bitmask(), v.eq(b'\t').bitmask());
        l.ascii(one, ends, tabs);
        if tabs != 0 && one | ends | tabs == u64::MAX && !lines && !want_words {
            at = scan_tabs(d, at, &mut l);
        }
    }
    set_line(c, l);
    c.lines = c.lines.saturating_add(n);
    c.words = c.words.saturating_add(words);
    if want_words {
        c.in_word = before != 0;
    }
    let w = Wants {
        lines,
        words: want_words,
        max_line: true,
        ..Wants::default()
    };
    c.steps(&d[at..], w);
}

/// Goes back over the bytes of a scalar that continues behind `at`.
fn scalar_start(d: &[u8], at: usize) -> usize {
    let back = (1..=3.min(at)).find(|n| d[at - n] & 0xc0 != 0x80);
    match back {
        Some(n) => {
            let len = match d[at - n] {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => 1,
            };
            if len > n { at - n } else { at }
        }
        None => at,
    }
}

/// Skips the rest of a scalar that began before `at`.
fn skip_rest(d: &[u8], at: usize, most: usize) -> usize {
    let limit = (at + most).min(d.len());
    (at..limit).find(|i| d[*i] & 0xc0 != 0x80).unwrap_or(limit)
}

/// Widths of a span that is known to be valid. It stops at a block that is all ASCII.
#[inline(never)]
pub fn scan_valid(
    d: &[u8],
    mut at: usize,
    end: usize,
    l: &mut Line,
    chars: Option<&mut u64>,
) -> usize {
    if at >= d.len() {
        return at;
    }
    let mut n = 0;
    while at + 67 <= end {
        let v = U8x64::load(d, at);
        if !v.any_high() {
            break;
        }
        let leads = v.ge(0xc0).bitmask();
        n += (leads | !v.high().bitmask()).count_ones();
        let (mut one, mut two) = (printable(v).bitmask(), 0);
        let hard = uniform_leads(v, leads, &mut one, &mut two);
        if hard != 0 {
            other_leads(d, at, hard, &mut one, &mut two);
        }
        l.any(one, two, line_ends(v).bitmask(), v.eq(b'\t').bitmask());
        at += 64;
    }
    if let Some(chars) = chars {
        *chars += u64::from(n);
    }
    skip_rest(d, at, 3)
}

/// Widths of anything. Only ASCII and complete scalars take columns: what is broken takes none.
#[inline(never)]
pub fn scan_broken(d: &[u8], from: usize, stop: usize, l: &mut Line) -> usize {
    let stop = stop.min(d.len().saturating_sub(8));
    let mut at = from;
    while at + 64 <= stop {
        let v = U8x64::load(d, at);
        let ends = line_ends(v).bitmask();
        let mut one = printable(v).bitmask();
        let tabs = v.eq(b'\t').bitmask();
        if v.any_high() {
            let mut two = 0;
            let window = d[at..].first_chunk().expect("67 bytes");
            let leads = starts(window, &START_LOW).has(0x7e).bitmask();
            let hard = uniform_leads(v, leads, &mut one, &mut two);
            if hard != 0 {
                other_leads(d, at, hard, &mut one, &mut two);
            }
            l.any(one, two, ends, tabs);
        } else {
            l.ascii(one, ends, tabs);
        }
        at += 64;
    }
    if at == from {
        from
    } else {
        skip_rest(d, at, 5)
    }
}

/// How the text outside ASCII has turned out so far.
pub struct Spans {
    /// The bytes to check at once, which grow while the text is valid.
    pub size: usize,
    pub broken: u32,
    /// The text up to here is known to be valid.
    pub valid: usize,
}

/// Text outside ASCII, from `at` until a block that is all ASCII.
#[cfg_attr(not(target_arch = "x86_64"), inline(never))]
#[cfg_attr(target_arch = "x86_64", inline(always))]
pub fn scan_other(
    c: &mut Counts,
    d: &[u8],
    mut at: usize,
    l: &mut Line,
    spans: &mut Spans,
    w: Wants,
) -> usize {
    while d.len().saturating_sub(at) >= 64 {
        if !U8x64::load(d, at).any_high() {
            break;
        }
        let mut chars = 0;
        if at < spans.valid {
            let next = scan_valid(d, at, spans.valid, l, w.chars.then_some(&mut chars));
            if next > at {
                c.chars = c.chars.saturating_add(chars);
                at = next;
                continue;
            }
            spans.valid = 0;
        }
        let left = d.len() - at;
        // The checker looks at the 3 bytes before a span, which has to start with a scalar.
        let len = spans.size.min(left) / 64 * 64;
        let checked = at >= 3 && left >= 96 && scalar_start(d, at) == at;
        if checked && check_span(d, at, len).is_some() {
            let end = scalar_start(d, at + len);
            let next = scan_valid(d, at, end, l, w.chars.then_some(&mut chars));
            if next > at {
                c.chars = c.chars.saturating_add(chars);
                at = next;
                spans.valid = end;
                spans.broken = 0;
                spans.size = (spans.size / 64 * 256).min(SPAN);
                continue;
            }
        } else {
            spans.broken = (spans.broken + 1).min(2);
            spans.size = 128;
        }
        let skip = if spans.broken >= 2 { 65536 } else { 512 };
        let next = scan_broken(d, at, at + skip, l);
        if next > at {
            if w.chars {
                let mut other = Counts::new(c.enc);
                words::scan_chars(&mut other, &d[at..next], false);
                c.chars = c.chars.saturating_add(other.chars);
            }
            at = next;
            continue;
        }
        // Too close to the end for blocks.
        set_line(c, *l);
        let stop = at + 64;
        while at < d.len() && (at < stop || c.pending.need > 0) {
            c.step(d[at], w);
            at += 1;
        }
        *l = line_of(c);
    }
    at
}

/// UTF-8 text, with characters in the same pass if they are wanted.
#[inline(never)]
fn scan_utf8(c: &mut Counts, d: &[u8], want_chars: bool) {
    let w = Wants {
        chars: want_chars,
        max_line: true,
        ..Wants::default()
    };
    let mut at = 0;
    while at < d.len() && c.pending.need > 0 {
        c.step(d[at], w);
        at += 1;
    }
    let mut l = line_of(c);
    let mut spans = Spans {
        size: SPAN,
        broken: 0,
        valid: 0,
    };
    let mut chars = 0;
    while d.len() - at >= 64 && c.pending.need == 0 {
        let v = U8x64::load(d, at);
        let (ends, plain) = (line_ends(v), printable(v));
        if (plain | ends).all() {
            l.plain(ends.bitmask());
            chars += 64;
            at += 64;
            continue;
        }
        if !v.any_high() {
            let from = at;
            let (one, ends, tabs) = (plain.bitmask(), ends.bitmask(), v.eq(b'\t').bitmask());
            l.ascii(one, ends, tabs);
            at += 64;
            if tabs != 0 && one | ends | tabs == u64::MAX {
                at = scan_tabs(d, at, &mut l);
            }
            chars += (at - from) as u64;
            continue;
        }
        at = scan_other(c, d, at, &mut l, &mut spans, w);
    }
    if want_chars {
        c.chars = c.chars.saturating_add(chars);
    }
    set_line(c, l);
    for &b in &d[at..] {
        c.step(b, w);
    }
}
