//! `apps/bwc/bwc_tests.blood`, ported test by test: everything about counting. The helpers below
//! give this crate's functions the shapes the original tests use.
#![expect(
    clippy::needless_range_loop,
    clippy::manual_memcpy,
    clippy::vec_init_then_push,
    reason = "the loops follow the original, so that both can be compared line by line"
)]
use super::width::{self, Line};
use super::words::{self, Lines};
use super::{Encoding, max_line};
use crate::simd::load;

pub use super::Wants;

/// The counts and the state between chunks, as the original names them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Counts {
    pub lines: usize,
    pub words: usize,
    pub bytes: usize,
    pub chars: usize,
    pub max_line: usize,
    pub in_word: bool,
    pub linepos: usize,
    pub need: u8,
    pub cp: u32,
    pub lo: u8,
    pub hi: u8,
    pub enc: Encoding,
}

impl From<super::Counts> for Counts {
    fn from(c: super::Counts) -> Counts {
        Counts {
            lines: c.lines as usize,
            words: c.words as usize,
            bytes: c.bytes as usize,
            chars: c.chars as usize,
            max_line: c.max_line as usize,
            in_word: c.in_word,
            linepos: c.column as usize,
            need: c.pending.need,
            cp: c.pending.cp,
            lo: c.pending.lo,
            hi: c.pending.hi,
            enc: c.enc,
        }
    }
}

impl From<Counts> for super::Counts {
    fn from(c: Counts) -> super::Counts {
        super::Counts {
            lines: c.lines as u64,
            words: c.words as u64,
            bytes: c.bytes as u64,
            chars: c.chars as u64,
            max_line: c.max_line as u64,
            in_word: c.in_word,
            column: c.linepos as u64,
            pending: super::Pending {
                need: c.need,
                cp: c.cp,
                lo: c.lo,
                hi: c.hi,
            },
            enc: c.enc,
        }
    }
}

impl Counts {
    pub fn new(enc: Encoding) -> Counts {
        super::Counts::new(enc).into()
    }

    fn with(&mut self, f: impl FnOnce(&mut super::Counts)) {
        let mut c = (*self).into();
        f(&mut c);
        *self = c.into();
    }
}

fn scan(c: &mut Counts, d: impl AsRef<[u8]>, w: Wants) {
    c.with(|c| c.scan(d.as_ref(), w));
}

fn step(c: &mut Counts, b: u8, w: Wants) {
    c.with(|c| c.step(b, w));
}

fn finish(c: &mut Counts, w: Wants) -> Counts {
    c.with(|c| c.finish(w));
    *c
}

fn add(c: &mut Counts, other: Counts) {
    c.with(|c| c.add(&other.into()));
}

fn scan_chars_only(c: &mut Counts, d: impl AsRef<[u8]>, w: Wants) {
    c.with(|c| words::scan_chars(c, d.as_ref(), w.lines));
}

fn scan_words_chars_utf8(c: &mut Counts, d: impl AsRef<[u8]>, lines: bool) {
    let w = Wants {
        lines,
        words: true,
        chars: true,
        ..Wants::default()
    };
    c.with(|c| words::scan(c, d.as_ref(), w));
}

fn scan_max_line_utf8_all(c: &mut Counts, d: impl AsRef<[u8]>, w: Wants) {
    c.with(|c| max_line::scan(c, d.as_ref(), w));
}

/// Merges the counts of `scan_wide` the way `scan_utf8` does.
fn scan_words_utf8_wide(
    d: impl AsRef<[u8]>,
    at: usize,
    end: usize,
    lines: bool,
    w: &mut usize,
    l: &mut usize,
    before: &mut usize,
) -> usize {
    let (mut found, mut words, mut open) = (Lines::new(), 0, *before as u64);
    let at = words::scan_wide(
        d.as_ref(),
        at,
        end,
        lines,
        &mut words,
        &mut open,
        &mut found,
    );
    found.flush();
    *w = w.saturating_add(words as usize);
    *l = l.saturating_add(found.total as usize);
    *before = open as usize;
    at
}

fn with_line<T>(linepos: &mut usize, max: &mut usize, f: impl FnOnce(&mut Line) -> T) -> T {
    let mut l = Line {
        column: *linepos as u64,
        longest: *max as u64,
    };
    let result = f(&mut l);
    (*linepos, *max) = (l.column as usize, l.longest as usize);
    result
}

fn scan_max_line_utf8_valid_span(
    d: impl AsRef<[u8]>,
    at: usize,
    end: usize,
    linepos: &mut usize,
    max: &mut usize,
) -> usize {
    with_line(linepos, max, |l| {
        max_line::scan_valid(d.as_ref(), at, end, l, None)
    })
}

fn scan_max_line_utf8_invalid(
    d: impl AsRef<[u8]>,
    at: usize,
    stop: usize,
    linepos: &mut usize,
    max: &mut usize,
) -> usize {
    with_line(linepos, max, |l| {
        max_line::scan_broken(d.as_ref(), at, stop, l)
    })
}

fn scan_max_line_utf8_nonascii(
    d: impl AsRef<[u8]>,
    at: usize,
    c: &mut Counts,
    linepos: &mut usize,
    max: &mut usize,
    span_cap: &mut usize,
    bad_streak: &mut usize,
) -> usize {
    let w = Wants {
        max_line: true,
        ..Wants::default()
    };
    let mut spans = max_line::Spans {
        size: *span_cap,
        broken: (*bad_streak).min(2) as u32,
        valid: 0,
    };
    let mut real = (*c).into();
    let at = with_line(linepos, max, |l| {
        max_line::scan_other(&mut real, d.as_ref(), at, l, &mut spans, w)
    });
    *c = real.into();
    (*span_cap, *bad_streak) = (spans.size, spans.broken as usize);
    at
}

fn resolve_hard_max_line64(
    d: impl AsRef<[u8]>,
    at: usize,
    hard: usize,
    w1: &mut usize,
    w2: &mut usize,
) {
    let (mut one, mut two) = (*w1 as u64, *w2 as u64);
    width::other_leads(d.as_ref(), at, hard as u64, &mut one, &mut two);
    (*w1, *w2) = (one as usize, two as usize);
}

fn advance_tabs_ascii(max: usize, linepos: usize, ends: usize, tab: usize) -> (usize, usize) {
    let (mut linepos, mut max) = (linepos, max);
    with_line(&mut linepos, &mut max, |l| {
        l.plain_tabs(ends as u64, tab as u64);
    });
    (linepos, max)
}

fn count_utf8_chars_simd(d: impl AsRef<[u8]>, start: usize, stop: usize) -> (usize, usize) {
    let (at, n) = words::count_chars(d.as_ref(), start, stop);
    (at, n as usize)
}

/// Blocks are always full here, so a shorter span goes to the top of one, behind bytes that
/// continue what was open before it.
fn count_word_starts(wm: usize, len: usize, prev: usize) -> (usize, usize) {
    let free = 64 - len as u32;
    let mut before = prev as u64 & 1;
    let padding = if before == 1 { u64::MAX } else { 0 };
    let span = (wm as u64).checked_shl(free).unwrap_or(0);
    let word = span | padding.checked_shr(len as u32).unwrap_or(0);
    let starts = words::word_starts(word, &mut before);
    (starts as usize, before as usize)
}

/// Looks for white space of two bytes and of three that starts with these, in every lane.
fn wide_space_nibble32(first: u8, second: u8, third: u8) -> (u32, u32) {
    let (mut two, mut three) = (0, 0);
    for at in 0..64 {
        let mut d = [b' '; 66];
        d[at..at + 3].copy_from_slice(&[first, second, third]);
        let found = words::wide_space(&d, 0, load(&d, 0));
        two |= found.0;
        three |= found.1;
    }
    assert!([0, u64::MAX].contains(&two) && [0, u64::MAX].contains(&three));
    (two as u32, three as u32)
}

fn pack_wide_space_64(two0: u32, three0: u32, two1: u32, three1: u32) -> (usize, usize) {
    let join = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
    let (now, next) = words::wide_bytes(join(two0, two1), join(three0, three1));
    (now as usize, next as usize)
}

pub fn is_word_space(cp: u32) -> bool {
    super::is_word_space(cp)
}

/// The single-byte locale has no scalars, so the encoding does not matter here.
fn char_width(cp: u32, _: Encoding) -> usize {
    width::char_width(cp) as usize
}

/// The bytes of a scalar, or of a surrogate, lowest first.
fn encoded(cp: u32) -> u32 {
    let six = |n: u32| 0x80 | cp >> (6 * n) & 0x3f;
    match cp {
        0..0x80 => cp,
        0x80..0x800 => 0xc0 | cp >> 6 | six(0) << 8 | 0xbf_0000,
        0x800..0x1_0000 => 0xe0 | cp >> 12 | six(1) << 8 | six(0) << 16,
        _ => 0xf0 | cp >> 18 | six(2) << 8 | six(1) << 16 | six(0) << 24,
    }
}

/// The width from the tables that the scans use. ASCII and what four bytes cannot hold never get
/// there.
fn fast_utf8_width(cp: u32) -> usize {
    match cp {
        0..0x80 => char_width(cp, Encoding::Utf8),
        0x80..0x20_0000 => width::columns(encoded(cp)).count_ones() as usize,
        _ => width::char_width(cp) as usize,
    }
}

/// The widths of the 64 scalars from `base` on, from the classes that are compared in blocks: a
/// bit for each scalar with `target` columns.
fn width_mask(base: u32, target: usize) -> usize {
    let mut mask = 0;
    for part in 0..4 {
        let (mut d, mut hard) = ([b' '; 67], 0);
        for i in 0..16 {
            let b = encoded(base + part * 16 + i).to_le_bytes();
            let at = i as usize * 4;
            d[at..at + 4].copy_from_slice(&b);
            hard |= 1 << at;
        }
        let (mut one, mut two) = (0, 0);
        width::other_leads(&d, 0, hard, &mut one, &mut two);
        for i in 0..16 {
            let columns = (one >> (4 * i) & 1) + (two >> (4 * i) & 1);
            mask |= usize::from(columns as usize == target) << (part as usize * 16 + i);
        }
    }
    mask
}

const UTF8_SPAN_MAX: usize = words::SPAN;
/// The most Blood counts at once. Here the whole range is counted.
const UTF8_COUNT_CHUNK: usize = 8128;

pub fn all_wants() -> Wants {
    Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: true,
        max_line: true,
    }
}

pub fn bytes_only() -> Wants {
    Wants {
        bytes: true,
        ..Wants::default()
    }
}

/// The counts of raw bytes, for input that is not UTF-8 and cannot be a `str`.
pub fn counts_bytes(d: impl AsRef<[u8]>, w: Wants, enc: Encoding) -> Counts {
    let mut c = Counts::new(enc);
    scan(&mut c, d, w);
    finish(&mut c, w)
}

pub fn counts_of(text: impl AsRef<str>, w: Wants, enc: Encoding) -> Counts {
    counts_bytes(text.as_ref(), w, enc)
}

/// The counts of raw bytes fed in `size`-byte pieces, the way a file is.
pub fn chunked_bytes(whole: impl AsRef<[u8]>, size: usize, w: Wants, enc: Encoding) -> Counts {
    let mut c = Counts::new(enc);
    for part in whole.as_ref().chunks(size) {
        scan(&mut c, part, w);
    }
    finish(&mut c, w)
}

fn chunked(text: impl AsRef<str>, size: usize, w: Wants, enc: Encoding) -> Counts {
    chunked_bytes(text.as_ref(), size, w, enc)
}

/// The counts of raw bytes with one byte at a time, so a fast path is proven against the walk
/// `wc` itself describes.
pub fn ref_counts(d: impl AsRef<[u8]>, w: Wants, enc: Encoding) -> Counts {
    let d = d.as_ref();
    let mut slow = super::Counts::new(enc);
    slow.bytes = d.len() as u64;
    for &b in d {
        if w.lines && b == b'\n' {
            slow.lines += 1;
        }
        slow.step(b, w);
    }
    slow.finish(w);
    slow.into()
}

#[test]
fn empty_input_counts_nothing() {
    let c: Counts = counts_of("", all_wants(), Encoding::Utf8);
    assert!(c.lines == 0 && c.words == 0 && c.bytes == 0 && c.chars == 0 && c.max_line == 0);
}

#[test]
fn a_line_without_its_newline_still_counts_its_word_bytes_and_width() {
    let c: Counts = counts_of("abc", all_wants(), Encoding::Utf8);
    assert!(c.lines == 0);
    assert!(c.words == 1);
    assert!(c.bytes == 3);
    assert!(c.chars == 3);
    assert!(c.max_line == 3);
}

#[test]
fn crlf_ends_a_line_and_adds_no_width() {
    let c: Counts = counts_of("a\r\nb\r\n", all_wants(), Encoding::Utf8);
    assert!(c.lines == 2);
    assert!(c.words == 2);
    assert!(c.bytes == 6);
    assert!(c.chars == 6);
    assert!(c.max_line == 1);
}

#[test]
fn tabs_advance_to_the_next_eight_vertical_tab_and_form_feed_add_no_width() {
    let tab: Counts = counts_of("a\tb\n", all_wants(), Encoding::Utf8);
    assert!(tab.max_line == 9);
    let mut vt = "a".as_bytes().to_vec();
    vt.push(11u8);
    vt.push(b'b');
    vt.push(12u8);
    vt.extend_from_slice(b"c\n");
    let broke: Counts = counts_bytes(&vt, all_wants(), Encoding::Utf8);
    assert!(broke.words == 3);
    assert!(broke.max_line == 2);
}

#[test]
fn utf_8_counts_scalars_not_bytes_and_measures_their_display_width() {
    let accent: Counts = counts_of("é\n", all_wants(), Encoding::Utf8);
    assert!(accent.bytes == 3);
    assert!(accent.chars == 2);
    assert!(accent.max_line == 1);
    let cjk: Counts = counts_of("日本語\n", all_wants(), Encoding::Utf8);
    assert!(cjk.bytes == 10);
    assert!(cjk.chars == 4);
    assert!(cjk.max_line == 6);
}

#[test]
fn every_count_survives_a_chunk_boundary() {
    let text: &str = "ab é\nworld\n";
    let one: Counts = counts_of(text, all_wants(), Encoding::Utf8);
    for size in [1, 2, 3, 4, 5, 7, 64] {
        let got: Counts = chunked(text, size, all_wants(), Encoding::Utf8);
        assert!(got.lines == one.lines);
        assert!(got.words == one.words);
        assert!(got.bytes == one.bytes);
        assert!(got.chars == one.chars);
        assert!(got.max_line == one.max_line);
    }
}

#[test]
fn a_word_split_across_chunks_is_still_one_word() {
    let got: Counts = chunked("hello world", 3, all_wants(), Encoding::Utf8);
    assert!(got.words == 2);
}

#[test]
fn the_vectorized_line_only_path_agrees_with_the_full_walk() {
    let text: &str = "one\ntwo\nthree\n";
    let fast: Counts = counts_of(
        text,
        Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: false,
            max_line: false,
        },
        Encoding::Utf8,
    );
    let full: Counts = counts_of(text, all_wants(), Encoding::Utf8);
    assert!(fast.lines == full.lines);
    assert!(fast.bytes == full.bytes);
}

#[test]
fn a_multi_file_total_sums_counts_and_keeps_the_longest_line() {
    let mut total: Counts = Counts::new(Encoding::Utf8);
    add(&mut total, counts_of("a b\n", all_wants(), Encoding::Utf8));
    add(&mut total, counts_of("cccc\n", all_wants(), Encoding::Utf8));
    assert!(total.lines == 2);
    assert!(total.words == 3);
    assert!(total.bytes == 9);
    assert!(total.chars == 9);
    assert!(total.max_line == 4);
}

#[test]
fn uplus_2010_uplus_2027_punctuation_is_one_column_wide_not_zero() {
    let dash: Counts = counts_of(
        "\u{2014}\n\u{2013}\n\u{2019}\n",
        all_wants(),
        Encoding::Utf8,
    );
    assert!(dash.max_line == 1);
    assert!(dash.chars == 6);
    assert!(dash.lines == 3);
    let invisible: Counts = counts_of("a\u{200b}b\u{feff}c\n", all_wants(), Encoding::Utf8);
    assert!(invisible.max_line == 3);
    assert!(invisible.chars == 6);
}

#[test]
fn a_truncated_scalar_never_leaks_into_the_next_line() {
    let crlf_bytes: Vec<u8> = vec![0xc3u8, 10u8, 9u8, 10u8];
    let crlf: Counts = counts_bytes(&crlf_bytes, all_wants(), Encoding::Utf8);
    assert!(crlf.max_line == 8);
    assert!(crlf.chars == 3);
    let punct_bytes: Vec<u8> = vec![0xc3u8, 10u8, 0xe2u8, 0x80u8, 0x94u8, 10u8];
    let punct: Counts = counts_bytes(&punct_bytes, all_wants(), Encoding::Utf8);
    assert!(punct.max_line == 1);
    assert!(punct.chars == 3);
    assert!(punct.lines == 2);
}

#[test]
fn invalid_utf_8_counts_the_way_wc_m_under_lc_all_c_utf_8_does() {
    let lone_lead_bytes: Vec<u8> = vec![0xc3u8];
    assert!(counts_bytes(&lone_lead_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let lead_ascii_bytes: Vec<u8> = vec![0xc3u8, 0x61u8];
    assert!(counts_bytes(&lead_ascii_bytes, all_wants(), Encoding::Utf8).chars == 1);
    let lead_ff_bytes: Vec<u8> = vec![0xc3u8, 0xffu8];
    assert!(counts_bytes(&lead_ff_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let bad_middle_bytes: Vec<u8> = vec![0xe2u8, 0x28u8, 0xa1u8];
    assert!(counts_bytes(&bad_middle_bytes, all_wants(), Encoding::Utf8).chars == 1);
    let overlong_bytes: Vec<u8> = vec![0xc0u8, 0xafu8];
    assert!(counts_bytes(&overlong_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let stray_bytes: Vec<u8> = vec![0x80u8, 0x80u8];
    assert!(counts_bytes(&stray_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let surrogate_bytes: Vec<u8> = vec![0xedu8, 0xa0u8, 0x80u8];
    assert!(counts_bytes(&surrogate_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let emoji_bytes: Vec<u8> = vec![0xf0u8, 0x9fu8, 0x98u8, 0x80u8];
    let emoji: Counts = counts_bytes(&emoji_bytes, all_wants(), Encoding::Utf8);
    assert!(emoji.chars == 1);
    assert!(emoji.max_line == 2);
    let short_bytes: Vec<u8> = vec![0xf0u8, 0x9fu8, 0x98u8];
    assert!(counts_bytes(&short_bytes, all_wants(), Encoding::Utf8).chars == 0);
    let mixed_bytes: Vec<u8> = vec![0x61u8, 0xffu8, 0x62u8, 10u8];
    assert!(counts_bytes(&mixed_bytes, all_wants(), Encoding::Utf8).chars == 3);
}

#[test]
fn invalid_utf_8_counts_the_same_across_every_chunk_boundary() {
    let whole: Vec<u8> = vec![
        0xc3u8, 10u8, 0xe2u8, 0x28u8, 0xa1u8, 10u8, 0xf0u8, 0x9fu8, 0x98u8, 0x80u8,
    ];
    let one: Counts = counts_bytes(&whole, all_wants(), Encoding::Utf8);
    for size in [1, 2, 3, 5, 64] {
        let got: Counts = chunked_bytes(&whole, size, all_wants(), Encoding::Utf8);
        assert!(got.lines == one.lines);
        assert!(got.chars == one.chars);
        assert!(got.bytes == one.bytes);
        assert!(got.max_line == one.max_line);
        assert!(got.words == one.words);
    }
}

#[test]
fn words_split_on_unicode_spaces_and_invalid_bytes_word_as_gnu_wc_9_12_counts_them() {
    let nbsp: Counts = counts_of("a\u{a0}b\n", all_wants(), Encoding::Utf8);
    assert!(nbsp.words == 2);
    let ideographic: Counts = counts_of("a\u{3000}b\n", all_wants(), Encoding::Utf8);
    assert!(ideographic.words == 2);
    let em: Counts = counts_of("a\u{2003}b\n", all_wants(), Encoding::Utf8);
    assert!(em.words == 2);
    let joined_bytes: Vec<u8> = vec![0x61u8, 0xffu8, 0x62u8];
    assert!(counts_bytes(&joined_bytes, all_wants(), Encoding::Utf8).words == 1);
    // An invalid byte alone is an encoding error: no character, but still a word.
    let lone_bytes: Vec<u8> = vec![0xffu8];
    assert!(counts_bytes(&lone_bytes, all_wants(), Encoding::Utf8).words == 1);
    let split_bytes: Vec<u8> = vec![0x61u8, 0xc3u8, 0x62u8];
    assert!(counts_bytes(&split_bytes, all_wants(), Encoding::Utf8).words == 1);
    let control_bytes: Vec<u8> = vec![0x00u8];
    assert!(counts_bytes(&control_bytes, all_wants(), Encoding::Utf8).words == 1);
    let buried: Vec<u8> = vec![0x61u8, 0x01u8, 0x62u8, 0x7fu8];
    assert!(counts_bytes(&buried, all_wants(), Encoding::Utf8).words == 1);
    let spaced: &str = "a\u{3000}b\n";
    let whole: Counts = counts_of(spaced, all_wants(), Encoding::Utf8);
    for size in [1, 2, 3] {
        assert!(chunked(spaced, size, all_wants(), Encoding::Utf8).words == whole.words);
    }
}

#[test]
fn arabic_presentation_forms_are_width_1_and_kana_cjk_combining_marks_are_width_0() {
    for cp in 0xfec0u32..0xfefdu32 {
        assert!(char_width(cp, Encoding::Utf8) == 1);
    }
    for cp in 0xfdf0u32..0xfe00u32 {
        assert!(char_width(cp, Encoding::Utf8) == 1);
    }
    assert!(char_width(0x3099u32, Encoding::Utf8) == 0);
    assert!(char_width(0x309au32, Encoding::Utf8) == 0);
    for cp in 0x302au32..0x302eu32 {
        assert!(char_width(cp, Encoding::Utf8) == 0);
    }
    assert!(char_width(0xfeffu32, Encoding::Utf8) == 0);
    // Actual wide forms remain width 2, halfwidth stays width 1.
    for cp in 0xfe10u32..0xfe1au32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
    }
    assert!(char_width(0xfe30u32, Encoding::Utf8) == 2);
    assert!(char_width(0xfe6bu32, Encoding::Utf8) == 2);
    assert!(char_width(0xff01u32, Encoding::Utf8) == 2);
    assert!(char_width(0xff60u32, Encoding::Utf8) == 2);
    assert!(char_width(0xff61u32, Encoding::Utf8) == 1);
    let arabic: Counts = counts_of("\u{fec0}\u{fefc}\u{fdf2}\n", all_wants(), Encoding::Utf8);
    assert!(arabic.max_line == 3);
    // Hiragana KA (width 2) + combining voiced mark U+3099 (width 0) = width 2.
    let kana: Counts = counts_of("\u{304b}\u{3099}\n", all_wants(), Encoding::Utf8);
    assert!(kana.chars == 3);
    assert!(kana.max_line == 2);
}

#[test]
fn combining_marks_and_unicode_12_15_emoji_measure_the_width_a_terminal_gives_them() {
    // Devanagari KA + vowel sign U, Hebrew ALEF + sheva, Arabic BEH + fathatan, all width 0
    // combining marks over a width-1 base, and three emoji that are two columns wide.
    for cp in [0x0941u32, 0x05b0u32, 0x064bu32] {
        assert!(char_width(cp, Encoding::Utf8) == 0);
    }
    for cp in [0x2728u32, 0x26a1u32, 0x1fa84u32] {
        assert!(char_width(cp, Encoding::Utf8) == 2);
    }
    let deva: Counts = counts_of("\u{0915}\u{0941}\n", all_wants(), Encoding::Utf8);
    assert!(deva.chars == 3 && deva.max_line == 1);
    let hebrew: Counts = counts_of("\u{05d0}\u{05b0}\n", all_wants(), Encoding::Utf8);
    assert!(hebrew.chars == 3 && hebrew.max_line == 1);
    let arabic: Counts = counts_of("\u{0628}\u{064b}\n", all_wants(), Encoding::Utf8);
    assert!(arabic.chars == 3 && arabic.max_line == 1);
    let sparkles: Counts = counts_of("\u{2728}\u{26a1}\u{1fa84}\n", all_wants(), Encoding::Utf8);
    assert!(sparkles.chars == 4 && sparkles.max_line == 6);
    // The same bytes in the single-byte locale are no characters and no columns.
    let raw: Vec<u8> = "\u{2728}\n".as_bytes().to_vec();
    let c: Counts = counts_bytes(&raw, all_wants(), Encoding::Single);
    assert!(c.chars == 4 && c.max_line == 0);
}

#[test]
fn the_width_of_every_scalar_matches_glibc_wcwidths_own_table() {
    // The scalars where the Unicode 18 emoji data and glibc's wcwidth disagree, and the single
    // East Asian wide range and zero-wide medial that go the other way.
    for cp in [
        0x2630u32, 0x2637u32, 0x268au32, 0x268fu32, 0x1d300u32, 0x1d356u32, 0x1d360u32, 0x1d376u32,
        0x1f1e6u32, 0x1f1ffu32,
    ] {
        assert!(char_width(cp, Encoding::Utf8) == 1);
    }
    for cp in 0x3248u32..0x3250u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
    }
    assert!(char_width(0x1171eu32, Encoding::Utf8) == 0);
    // A flag is a pair of one-column regional indicators, so it is two columns wide.
    let flag: Counts = counts_of("🇺🇸\n", all_wants(), Encoding::Utf8);
    assert!(flag.max_line == 2);
    assert!(flag.chars == 3);
}

#[test]
fn uplus_2060_word_joiner_separates_words_as_gnu_wc_9_12_counts_it() {
    let joiner: Counts = counts_of("a\u{2060}b\n", all_wants(), Encoding::Utf8);
    assert!(joiner.words == 2);
    assert!(joiner.chars == 4);
    assert!(joiner.max_line == 2);
    // The other non-breaking separators GNU treats as spaces stay separators.
    for cp in [0x00a0u32, 0x2007u32, 0x202fu32] {
        assert!(is_word_space(cp));
    }
    // Zero-width space is printable neither as a space nor as a word.
    assert!(!is_word_space(0x200bu32));
}

#[test]
fn the_single_byte_locale_counts_bytes_splits_on_c_spaces_and_gives_high_bytes_no_width() {
    let chars: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let text: &str = "café\n";
    let bytes: Vec<u8> = text.as_bytes().to_vec();
    let utf: Counts = counts_bytes(&bytes, all_wants(), Encoding::Utf8);
    let raw: Counts = counts_bytes(&bytes, all_wants(), Encoding::Single);
    assert!(utf.chars == 5 && utf.max_line == 4);
    // Six bytes are six characters; the two UTF-8 bytes of é have no width.
    assert!(raw.chars == 6 && raw.bytes == 6);
    assert!(raw.max_line == 3);
    assert!(raw.words == 1);
    assert!(counts_bytes(&bytes, chars, Encoding::Single).chars == 6);
    // ASCII space, tab, CR, LF, VT and FF split words; every other byte joins or is ignored.
    for b in [9u8, 10u8, 11u8, 12u8, 13u8, 32u8] {
        let pair: Vec<u8> = vec![0x61u8, b, 0x62u8];
        let words: usize = if (b'\t'..=b'\r').contains(&b) || b == b' ' {
            2
        } else {
            1
        };
        assert!(
            counts_bytes(
                &pair,
                Wants {
                    lines: false,
                    words: true,
                    bytes: false,
                    chars: false,
                    max_line: false
                },
                Encoding::Single
            )
            .words
                == words
        );
    }
    // A control byte is neither a word character nor a separate word.
    let buried: Vec<u8> = vec![0x61u8, 0x01u8, 0x62u8, 0x7fu8];
    assert!(counts_bytes(&buried, all_wants(), Encoding::Single).words == 1);
    // A tab still advances to the next eight-column stop.
    let tabbed: Vec<u8> = vec![0x61u8, 9u8, 0x62u8, 10u8];
    assert!(counts_bytes(&tabbed, all_wants(), Encoding::Single).max_line == 9);
}

#[test]
fn the_single_byte_locale_words_every_byte_but_white_space_as_gnu_wc_9_12_under_lc_all_c() {
    let words: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    // A byte is a word unless it is ASCII white space or the non-breaking U+00A0 byte: a high
    // byte, a C0 control, NUL and DEL all open or join a word.
    assert!(counts_bytes(b"\xc3\xa9\n", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\xff", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\xff \xff", words, Encoding::Single).words == 2);
    assert!(counts_bytes(b"a\xffb", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\x80", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\xc2\x85", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"a\x01b", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\x01", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\x00", words, Encoding::Single).words == 1);
    assert!(counts_bytes(b"\x7f ", words, Encoding::Single).words == 1);
    // VT splits like the other ASCII spaces.
    assert!(counts_bytes(b"a\x0bb", words, Encoding::Single).words == 2);
    // U+00A0's byte is white space even though its UTF-8 encoding spans two bytes.
    assert!(counts_bytes(b"\xa0", words, Encoding::Single).words == 0);
    assert!(counts_bytes(b"a\xa0b", words, Encoding::Single).words == 2);
    // Printable ASCII words, and the bytes of a CJK scalar are one word a space splits.
    assert!(counts_bytes(b"one two\n", words, Encoding::Single).words == 2);
    assert!(counts_bytes(b"\xe8\xa1\x80 \xe6\xb6\xb2\n", words, Encoding::Single).words == 2);
}

#[test]
fn single_byte_words_across_a_64_byte_block_word_every_high_byte_run() {
    // One full vector block, so both SIMD word paths take it: twenty high bytes, a space, twenty
    // more, a space, then `x` and a high-byte tail. Each high-byte run is a word of its own, and
    // only `x` has width.
    let mut block: Vec<u8> = vec![];
    for _i in 0..20 {
        block.push(0xffu8)
    }
    block.push(32u8);
    for _i in 0..20 {
        block.push(0xffu8)
    }
    block.push(32u8);
    block.push(120u8);
    for _i in 0..21 {
        block.push(0xffu8)
    }
    assert!(block.len() == 64);
    let words: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    assert!(counts_bytes(&block, words, Encoding::Single).words == 3);
    // `-wL` takes the other vector path and must agree on the three words and the one-column `x`.
    let wl: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let c: Counts = counts_bytes(&block, wl, Encoding::Single);
    assert!(c.words == 3 && c.max_line == 3);
}

#[test]
fn scan_ascii_matches_step_byte_for_byte_across_all_128_ascii_values() {
    let mut sample: Vec<u8> = vec![];
    for b in 0..128 {
        sample.push(b as u8)
    }
    // Repeat with reverse order and word/line separators mixed in.
    for b in 0..128 {
        sample.push((127 - b) as u8)
    }
    sample.push(9u8);
    sample.push(65u8);
    sample.push(11u8);
    sample.push(66u8);
    sample.push(12u8);
    sample.push(67u8);
    sample.push(13u8);
    sample.push(10u8);
    let d: &[u8] = &sample;
    let combos: Vec<Wants> = vec![
        all_wants(),
        Wants::STANDARD,
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        },
        Wants {
            lines: true,
            words: false,
            bytes: true,
            chars: true,
            max_line: true,
        },
    ];
    for enc in [Encoding::Utf8, Encoding::Single] {
        for w in combos.clone() {
            let fast: Counts = counts_bytes(d, w, enc);
            let ref_c: Counts = ref_counts(d, w, enc);
            assert!(fast.lines == ref_c.lines);
            assert!(fast.words == ref_c.words);
            assert!(fast.bytes == ref_c.bytes);
            assert!(fast.chars == ref_c.chars);
            assert!(fast.max_line == ref_c.max_line);
        }
    }
}

#[test]
fn t_64_byte_simd_utf_8_and_ascii_paths_match_scalar_step_across_all_boundary_alignments() {
    let base: &str = "café naïve 日本語 αβγ — ’ 😀🚀 a\u{85}b\u{a0}c\u{1680}d\u{2000}e\u{200a}f\u{2028}g\u{2029}h\u{202f}i\u{205f}j\u{3000}k\n";
    let base_bytes: Vec<u8> = base.as_bytes().to_vec();
    // Valid + invalid restricted UTF-8 leads, surrogates, overlongs, C0/C1/DEL controls.
    let tricky: Vec<u8> = vec![
        0xe0u8, 0xa0u8, 0x80u8, 0x20u8, 0xedu8, 0x9fu8, 0xbfu8, 0x20u8, 0xf0u8, 0x90u8, 0x80u8,
        0x80u8, 0x20u8, 0xf4u8, 0x8fu8, 0xbfu8, 0xbfu8, 0x20u8, 0xc2u8, 0x80u8, 0x61u8, 0xc2u8,
        0x9fu8, 0x20u8, 0xe0u8, 0x80u8, 0x80u8, 0x20u8, 0xedu8, 0xa0u8, 0x80u8, 0x20u8, 0xf0u8,
        0x80u8, 0x80u8, 0x80u8, 0x20u8, 0xf4u8, 0x90u8, 0x80u8, 0x80u8, 0x20u8, 0xc0u8, 0xafu8,
        0xc1u8, 0x80u8, 0xf5u8, 0x80u8, 0x00u8, 0x7fu8, 0x0au8,
    ];
    let combos: Vec<Wants> = vec![
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        },
        Wants::STANDARD,
        Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: true,
            max_line: false,
        },
        all_wants(),
    ];
    for pad in 0..8 {
        let mut mixed: Vec<u8> = vec![];
        for _p in 0..pad {
            mixed.push(0x78u8)
        }
        for _r in 0..3 {
            for b in base_bytes.clone() {
                mixed.push(b)
            }
        }
        let valid_view: &[u8] = &mixed;
        for w in combos.clone() {
            let got: Counts = counts_bytes(valid_view, w, Encoding::Utf8);
            let want: Counts = ref_counts(valid_view, w, Encoding::Utf8);
            assert!(got.lines == want.lines && got.words == want.words);
            assert!(
                got.bytes == want.bytes && got.chars == want.chars && got.max_line == want.max_line
            );
        }
        for b in tricky.clone() {
            mixed.push(b)
        }
        for b in base_bytes.clone() {
            mixed.push(b)
        }
        let dirty_view: &[u8] = &mixed;
        for w in combos.clone() {
            let got: Counts = counts_bytes(dirty_view, w, Encoding::Utf8);
            let want: Counts = ref_counts(dirty_view, w, Encoding::Utf8);
            assert!(got.lines == want.lines && got.words == want.words);
            assert!(
                got.bytes == want.bytes && got.chars == want.chars && got.max_line == want.max_line
            );
        }
        for sz in [61, 62, 63, 64, 65] {
            let w: Wants = Wants {
                lines: true,
                words: true,
                bytes: true,
                chars: true,
                max_line: false,
            };
            let got: Counts = chunked_bytes(dirty_view, sz, w, Encoding::Utf8);
            let want: Counts = ref_counts(dirty_view, w, Encoding::Utf8);
            assert!(got.lines == want.lines && got.words == want.words && got.chars == want.chars);
        }
    }
    // Pure ASCII > 192 bytes for 64-byte -L line-length path (with and without trailing newline).
    let mut ascii: Vec<u8> = vec![];
    for i in 0..210 {
        if i == 17 || i == 63 || i == 64 || i == 128 || i == 190 {
            ascii.push(10u8)
        } else {
            ascii.push(97u8)
        }
    }
    let wl: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    assert!(
        counts_bytes(&ascii, wl, Encoding::Utf8).max_line
            == ref_counts(&ascii, wl, Encoding::Utf8).max_line
    );
}

#[test]
fn l_never_carries_a_truncated_scalar_across_an_ascii_simd_block() {
    // A 3-byte lead ends the first 64-byte block, 64 all-ASCII bytes follow, then the two bytes
    // that would complete it: the lead is invalid, so all three count nothing and the line is the
    // 127 'a's. Carrying a pending lead into the ASCII block fuses them into a phantom U+2000.
    let mut d: Vec<u8> = vec![];
    for _i in 0..63 {
        d.push(97u8)
    }
    d.push(0xe2u8);
    for _i in 0..64 {
        d.push(97u8)
    }
    d.push(0x80u8);
    d.push(0x80u8);
    d.push(10u8);
    let w: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: true,
        max_line: true,
    };
    let want: Counts = ref_counts(&d, w, Encoding::Utf8);
    let got: Counts = counts_bytes(&d, w, Encoding::Utf8);
    assert!(got.chars == want.chars && got.max_line == want.max_line && got.words == want.words);
    assert!(got.chars == 128 && got.max_line == 127 && got.words == 1);
    for size in [1, 63, 64, 65, 128, 131] {
        let piece: Counts = chunked_bytes(&d, size, w, Encoding::Utf8);
        assert!(
            piece.chars == want.chars
                && piece.max_line == want.max_line
                && piece.words == want.words
        );
    }
}

#[test]
fn tab_indented_l_advances_by_tab_and_newline_not_by_byte() {
    let wl: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let wlw: Wants = Wants {
        lines: true,
        words: true,
        bytes: false,
        chars: false,
        max_line: true,
    };
    // Tabs at every column, one per line, then a long block of tab-indented lines.
    let mut text: Vec<u8> = vec![];
    for pad in 0..17 {
        for _p in 0..pad {
            text.push(120u8)
        }
        text.push(9u8);
        text.push(121u8);
        text.push(10u8);
    }
    for i in 0..600 {
        text.push(97u8);
        text.push(98u8);
        text.push(9u8);
        text.push(99u8);
        text.push(9u8);
        text.push(100u8);
        if i % 7 == 0 {
            text.push(10u8)
        } else {
            text.push(101u8)
        }
    }
    text.push(10u8);
    for w in [wl, wlw] {
        for enc in [Encoding::Utf8, Encoding::Single] {
            let want: Counts = ref_counts(&text, w, enc);
            let fast: Counts = counts_bytes(&text, w, enc);
            assert!(fast.max_line == want.max_line);
            assert!(fast.words == want.words);
            assert!(fast.lines == want.lines);
            // Every chunk size keeps the tab column and every count.
            for size in [1, 2, 3, 5, 61, 64, 65, 128, 131] {
                let piece: Counts = chunked_bytes(&text, size, w, enc);
                assert!(piece.max_line == want.max_line);
                assert!(piece.words == want.words);
                assert!(piece.lines == want.lines);
            }
        }
    }
}

#[test]
fn huge_counts_saturate_at_u64_max_without_trapping_or_wrapping() {
    let near: usize = usize::MAX - 2;
    let mut a: Counts = Counts::new(Encoding::Utf8);
    a.lines = near;
    a.words = near;
    a.bytes = near;
    a.chars = near;
    a.max_line = 5;
    let mut b: Counts = Counts::new(Encoding::Utf8);
    b.lines = 10;
    b.words = 10;
    b.bytes = 10;
    b.chars = 10;
    b.max_line = 9;
    add(&mut a, b);
    assert!(a.lines == usize::MAX && a.words == usize::MAX);
    assert!(a.bytes == usize::MAX && a.chars == usize::MAX && a.max_line == 9);

    // Fast paths (-lwc, -m, -L, -wL) saturate across > 64-byte chunks too.
    let mut chunk: Vec<u8> = vec![];
    for _i in 0..80 {
        chunk.push(97u8);
        chunk.push(32u8)
    }
    chunk.push(10u8);
    let mut s1: Counts = Counts::new(Encoding::Utf8);
    s1.lines = usize::MAX;
    s1.words = near;
    s1.bytes = near;
    s1.chars = near;
    scan(
        &mut s1,
        &chunk,
        Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: true,
            max_line: false,
        },
    );
    assert!(
        s1.lines == usize::MAX
            && s1.words == usize::MAX
            && s1.bytes == usize::MAX
            && s1.chars == usize::MAX
    );

    let mut s2: Counts = Counts::new(Encoding::Utf8);
    s2.chars = near;
    s2.bytes = near;
    scan(
        &mut s2,
        &chunk,
        Wants {
            lines: false,
            words: false,
            bytes: true,
            chars: true,
            max_line: false,
        },
    );
    assert!(s2.chars == usize::MAX && s2.bytes == usize::MAX);

    let mut s3: Counts = Counts::new(Encoding::Utf8);
    s3.linepos = near;
    scan(
        &mut s3,
        b"\tabc\n",
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        },
    );
    assert!(s3.max_line == usize::MAX && s3.linepos == 0);
}

#[test]
fn uplus_0085_words_while_uplus_2028_and_uplus_2029_separate_words_as_gnu_wc_9_12() {
    // glibc's iswspace rejects U+0085, so it joins a word, and accepts the two line separators.
    let nel: Counts = counts_of("a\u{85}b\n", all_wants(), Encoding::Utf8);
    assert!(nel.words == 1 && nel.max_line == 2 && nel.chars == 4);
    for s in ["a\u{2028}b\n", "a\u{2029}b\n"] {
        let got: Counts = counts_of(s, all_wants(), Encoding::Utf8);
        assert!(got.words == 2 && got.max_line == 2 && got.chars == 4);
    }
    assert!(counts_of("\u{85}\n", all_wants(), Encoding::Utf8).words == 1);
    for s in ["\u{2028}\n", "\u{2029}\n"] {
        assert!(counts_of(s, all_wants(), Encoding::Utf8).words == 0);
    }
}

#[test]
fn simd_fast_path_utf_8_lead_ranges_and_kana_shortcut_match_char_width_and_is_word_space() {
    // W1_WORD lead bytes: 0xC3..=0xCB, 0xCE..=0xD1, 0xD3..=0xD5
    for lead in 0xC3u32..0xCCu32 {
        let base: u32 = (lead & 31u32) << 6;
        for off in 0u32..64u32 {
            let cp: u32 = base + off;
            assert!(char_width(cp, Encoding::Utf8) == 1);
            assert!(!is_word_space(cp));
        }
    }
    for lead in 0xCEu32..0xD2u32 {
        let base: u32 = (lead & 31u32) << 6;
        for off in 0u32..64u32 {
            let cp: u32 = base + off;
            assert!(char_width(cp, Encoding::Utf8) == 1);
            assert!(!is_word_space(cp));
        }
    }
    for lead in 0xD3u32..0xD6u32 {
        let base: u32 = (lead & 31u32) << 6;
        for off in 0u32..64u32 {
            let cp: u32 = base + off;
            assert!(char_width(cp, Encoding::Utf8) == 1);
            assert!(!is_word_space(cp));
        }
    }
    // W2_WORD lead bytes: 0xE4..=0xE9 (U+4000..=U+9FFF) and 0xEB..=0xEC (U+B000..=U+CFFF)
    for cp in 0x4000u32..0xA000u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
        assert!(!is_word_space(cp));
    }
    for cp in 0xB000u32..0xD000u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
        assert!(!is_word_space(cp));
    }
    // Inline Hiragana/Katakana width-2 shortcut inside try_utf8_max_line64
    for cp in 0x3041u32..0x3097u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
        assert!(!is_word_space(cp));
    }
    for cp in 0x309Bu32..0x3100u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2);
        assert!(!is_word_space(cp));
    }
}

#[test]
fn single_byte_and_utf_8_l_simd_paths_match_scalar_step() {
    let mut bin: Vec<u8> = vec![];
    for _rep in 0..3 {
        for b in 0..256 {
            bin.push(b as u8)
        }
    }
    bin.push(0u8);
    bin.push(97u8);
    bin.push(0u8);
    bin.push(98u8);
    bin.push(32u8);
    bin.push(255u8);
    bin.push(99u8);
    let mixed_s: &str =
        "café Ω Я\u{0483}日本語あアか\u{3099}한글🚀🇺🇸\ta\u{00a0}b\u{3000}c\u{200b}d\u{2060}e\n";
    let mut mixed: Vec<u8> = vec![];
    for _r in 0..6 {
        let piece: Vec<u8> = mixed_s.as_bytes().to_vec();
        for i in 0..piece.len() {
            mixed.push(piece[i])
        }
    }
    // Inject C1 control, U+2028, and invalid bytes across 64-byte boundaries.
    mixed.push(0xC2u8);
    mixed.push(0x85u8);
    mixed.push(0xE2u8);
    mixed.push(0x80u8);
    mixed.push(0xA8u8);
    mixed.push(0xFFu8);
    mixed.push(0x61u8);
    mixed.push(0x00u8);
    mixed.push(0x62u8);
    mixed.push(10u8);

    let combos: Vec<Wants> = vec![
        all_wants(),
        Wants::STANDARD,
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        },
        Wants {
            lines: true,
            words: false,
            bytes: false,
            chars: true,
            max_line: false,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: false,
            max_line: true,
        },
        Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: false,
            max_line: true,
        },
        Wants {
            lines: false,
            words: false,
            bytes: false,
            chars: true,
            max_line: true,
        },
    ];
    for enc in [Encoding::Single, Encoding::Utf8] {
        for w in combos.clone() {
            let gb: Counts = counts_bytes(&bin, w, enc);
            let rb: Counts = ref_counts(&bin, w, enc);
            assert!(
                gb.lines == rb.lines
                    && gb.words == rb.words
                    && gb.chars == rb.chars
                    && gb.max_line == rb.max_line
            );
            let gm: Counts = counts_bytes(&mixed, w, enc);
            let rm: Counts = ref_counts(&mixed, w, enc);
            assert!(
                gm.lines == rm.lines
                    && gm.words == rm.words
                    && gm.chars == rm.chars
                    && gm.max_line == rm.max_line
            );
            let cm: Counts = chunked_bytes(&mixed, 63, w, enc);
            assert!(
                cm.lines == rm.lines
                    && cm.words == rm.words
                    && cm.chars == rm.chars
                    && cm.max_line == rm.max_line
            );
        }
    }
}

#[test]
fn chars_only_counts_the_same_at_every_chunk_split_including_inside_a_scalar() {
    // Valid scalars of every length, then an invalid run (overlong, surrogate, stray, lone 0xFF)
    // that straddles the boundary, then more valid scalars: a chunk that opens inside a sequence
    // must hand the already counted lead to the next chunk, and a chunk that opens on a fresh
    // scalar must count it once.
    let base: &str = "caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f680} a\u{85}b\u{a0}x\n";
    let base_bytes: Vec<u8> = base.as_bytes().to_vec();
    let mut d: Vec<u8> = vec![];
    for _r in 0..4 {
        for b in base_bytes.clone() {
            d.push(b)
        }
    }
    let poison: Vec<u8> = vec![
        0xe0u8, 0x80u8, 0x80u8, 0x20u8, 0xedu8, 0xa0u8, 0x80u8, 0x20u8, 0x80u8, 0x20u8, 0xffu8,
        0x20u8, 0xc0u8, 0xafu8, 0x20u8, 0xf0u8, 0x9fu8, 0x92u8, 0x20u8, 0xf0u8, 0x80u8, 0x80u8,
        0x80u8, 0x20u8,
    ];
    for b in poison.clone() {
        d.push(b)
    }
    for b in base_bytes.clone() {
        d.push(b)
    }
    let view: &[u8] = &d;
    let w: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let want: Counts = ref_counts(view, w, Encoding::Utf8);
    // Every split from one byte to past two full 64-byte blocks, so the scalar tail either side
    // of the vector pass and the chunk head are all exercised.
    for size in 1..200 {
        let got: Counts = chunked_bytes(view, size, w, Encoding::Utf8);
        assert!(got.chars == want.chars);
    }
    // The same stream cut back by up to three bytes, so the last scalar is unfinished and counts
    // nothing, at sizes that leave it in the vector tail.
    let sizes: Vec<usize> = vec![1, 2, 65, 66, 67, 68, 69, 128];
    for cut in 0..4 {
        let end: usize = d.len() - cut;
        let piece: &[u8] = &view[0..end];
        let ref_c: Counts = ref_counts(piece, w, Encoding::Utf8);
        for i in 0..sizes.len() {
            let got: Counts = chunked_bytes(piece, sizes[i], w, Encoding::Utf8);
            assert!(got.chars == ref_c.chars);
        }
    }
}

#[test]
fn m_rejects_overlong_truncated_and_surrogate_head_bytes_at_offsets_0_2_and_stays_invariant_across_chunk_splits()
 {
    let cm: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let lcm: Wants = Wants {
        lines: true,
        words: false,
        bytes: true,
        chars: true,
        max_line: false,
    };

    // Repro 1: overlong 4-byte sequence \xf0\x80\x80\x80 + 96 'a' -> 96 chars.
    let mut r1: Vec<u8> = vec![0xf0u8, 0x80u8, 0x80u8, 0x80u8];
    for _i in 0..96 {
        r1.push(b'a')
    }
    assert!(counts_bytes(&r1, cm, Encoding::Utf8).chars == 96);

    // Repro 2: truncated 2-byte lead \xc2 followed by "AA" + 97 'a' -> 99 chars.
    let mut r2: Vec<u8> = vec![0xc2u8, b'A', b'A'];
    for _i in 0..97 {
        r2.push(b'a')
    }
    assert!(counts_bytes(&r2, cm, Encoding::Utf8).chars == 99);

    // Repro 3: UTF-16 surrogate \xed\xa0\x80 + 97 'a' -> 97 chars.
    let mut r3: Vec<u8> = vec![0xedu8, 0xa0u8, 0x80u8];
    for _i in 0..97 {
        r3.push(b'a')
    }
    assert!(counts_bytes(&r3, cm, Encoding::Utf8).chars == 97);

    // Truncated lead overhanging lane 63 into scalar tail: 63 'a' + \xc2 + "aaa" -> 66 chars.
    let mut r_tail: Vec<u8> = vec![];
    for _i in 0..63 {
        r_tail.push(b'a')
    }
    r_tail.push(0xc2u8);
    r_tail.push(b'a');
    r_tail.push(b'a');
    r_tail.push(b'a');
    assert!(counts_bytes(&r_tail, cm, Encoding::Utf8).chars == 66);

    // All three repros at head/block offsets 0, 1, 2, 62, 63, 64 and across every chunk split 1..105.
    let seeds: Vec<Vec<u8>> = vec![r1, r2, r3, r_tail];
    for s_idx in 0..seeds.len() {
        let base_case: &[u8] = &seeds[s_idx];
        for lead_pad in [0, 1, 2, 62, 63, 64] {
            let mut buf: Vec<u8> = vec![];
            for _p in 0..lead_pad {
                buf.push(b'a')
            }
            for bi in 0..base_case.len() {
                buf.push(base_case[bi])
            }
            buf.push(b'\n');
            let whole: &[u8] = &buf;
            let want: Counts = ref_counts(whole, lcm, Encoding::Utf8);
            assert!(counts_bytes(whole, cm, Encoding::Utf8).chars == want.chars);
            assert!(counts_bytes(whole, lcm, Encoding::Utf8).chars == want.chars);
            for split in 1..105 {
                assert!(chunked_bytes(whole, split, cm, Encoding::Utf8).chars == want.chars);
            }
        }
    }
}

#[test]
fn single_byte_lc_all_c_w_words_high_bytes_as_gnu_wc_9_12_does() {
    let w_only: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    // é is two high bytes here: both are word bytes, one word, and neither has width.
    let e_acc: Vec<u8> = vec![0xc3u8, 0xa9u8, b'\n'];
    let c1: Counts = counts_bytes(&e_acc, all_wants(), Encoding::Single);
    assert!(c1.words == 1 && c1.lines == 1 && c1.chars == 3 && c1.bytes == 3 && c1.max_line == 0);

    // Two CJK scalars around a space are two words; the space is the widest column.
    let cjk_two: Vec<u8> = vec![0xe8u8, 0xa1u8, 0x80u8, b' ', 0xe6u8, 0xb6u8, 0xb2u8, b'\n'];
    assert!(counts_bytes(&cjk_two, w_only, Encoding::Single).words == 2);

    let mut dense: Vec<u8> = vec![];
    for _i in 0..40 {
        dense.push(0xc3u8);
        dense.push(0xa9u8);
        dense.push(b' ');
        dense.push(0xe8u8);
        dense.push(0xa1u8);
        dense.push(0x80u8);
        dense.push(b'\n');
    }
    // Forty lines of `é <CJK>`, 280 bytes: two words a line and one space of width a line.
    let want: Counts = ref_counts(&dense, all_wants(), Encoding::Single);
    assert!(want.words == 80);
    let got: Counts = counts_bytes(&dense, all_wants(), Encoding::Single);
    assert!(
        got.words == want.words
            && got.max_line == want.max_line
            && got.max_line == 1
            && got.lines == 40
    );
    for sz in [1, 2, 3, 63, 64, 65] {
        assert!(chunked_bytes(&dense, sz, w_only, Encoding::Single).words == 80);
        assert!(chunked_bytes(&dense, sz, all_wants(), Encoding::Single).words == 80);
    }
}

#[test]
fn the_utf_8_locale_words_every_scalar_but_white_space_as_gnu_wc_9_12_does() {
    let w_only: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    // An invalid byte is one encoding error: no character, but not white space, so it words.
    assert!(counts_bytes(b"\xff", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"a\xffb", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"\x80", w_only, Encoding::Utf8).words == 1);
    // A scalar the input ends inside is an encoding error too.
    assert!(counts_bytes(b"\xe2\x80", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"a\xe2", w_only, Encoding::Utf8).words == 1);
    // C0 controls and DEL word; U+0085 is not white space to glibc.
    assert!(counts_bytes(b"\x01", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"\x7f", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"a\x01b", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"\xc2\x85", w_only, Encoding::Utf8).words == 1);
    assert!(counts_bytes(b"a\xc2\x85b", w_only, Encoding::Utf8).words == 1);
    // Every non-breaking space separates words.
    for s in [
        "a\u{a0}b",
        "a\u{1680}b",
        "a\u{2000}b",
        "a\u{2007}b",
        "a\u{200a}b",
        "a\u{202f}b",
        "a\u{205f}b",
        "a\u{2060}b",
        "a\u{3000}b",
    ] {
        let d: Vec<u8> = s.as_bytes().to_vec();
        assert!(counts_bytes(&d, w_only, Encoding::Utf8).words == 2);
    }
    // The zero-width space is printable neither as a space nor as a break.
    let zw: Vec<u8> = "a\u{200b}b\n".as_bytes().to_vec();
    assert!(counts_bytes(&zw, w_only, Encoding::Utf8).words == 1);
}

fn word_edges_agree(d: &[u8]) -> bool {
    let w_only: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let wl: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let want: usize = counts_bytes(d, w_only, Encoding::Utf8).words;
    if counts_bytes(d, wl, Encoding::Utf8).words != want {
        return false;
    }
    for size in 1..d.len() + 1 {
        if chunked_bytes(d, size, w_only, Encoding::Utf8).words != want {
            return false;
        }
        if chunked_bytes(d, size, wl, Encoding::Utf8).words != want {
            return false;
        }
    }
    true
}

#[test]
fn utf_8_invalid_bytes_separators_and_truncated_scalars_word_the_same_in_every_chunk() {
    assert!(word_edges_agree(b"\xff"));
    assert!(word_edges_agree(b"a\xffb"));
    assert!(word_edges_agree(b"\x80"));
    assert!(word_edges_agree(b"\xe2\x80"));
    assert!(word_edges_agree(b"a\xe2"));
    assert!(word_edges_agree(b"\x01"));
    assert!(word_edges_agree(b"a\x01b"));
    assert!(word_edges_agree(b"a\xc2\x85b"));
    assert!(word_edges_agree(b"a\xe2\x80\xa8b\n"));
    assert!(word_edges_agree(b"a\xe2\x80\xa8b\xc2\x85c\n"));
    assert!(word_edges_agree(b"a\xc2\xa0b"));
    assert!(word_edges_agree(b"\xe2\x80\xa8\xc2\x85"));
}

#[test]
fn gnu_wc_on_glibc_counts_minimally_encoded_extended_characters_but_not_overlongs() {
    let bytes: Vec<u8> = vec![
        0xf4, 0x90, 0x80, 0x80, 0xf5, 0x80, 0x80, 0x80, 0xf8, 0x88, 0x80, 0x80, 0x80, 0xfc, 0x84,
        0x80, 0x80, 0x80, 0x80, 0xf8, 0x87, 0x80, 0x80, 0x80, 0xfc, 0x83, 0x80, 0x80, 0x80, 0x80,
    ];
    let got = counts_bytes(&bytes, all_wants(), Encoding::Utf8);
    assert!(got.chars == (if cfg!(target_os = "linux") { 4 } else { 0 }));
    assert!(got.max_line == 0);
    // Extended >= U+110000 sequences contribute 0 display columns under -L, matching GNU wc 9.4.
    let line_bytes: Vec<u8> = vec![
        b'a', b'b', b'c', 0xf4, 0x90, 0x80, 0x80, b'd', b'e', b'f', b'\n',
    ];
    assert!(counts_bytes(&line_bytes, all_wants(), Encoding::Utf8).max_line == 6);
}

#[test]
fn inline_width_shortcuts_match_char_width_and_is_word_space() {
    for cp in 0xAC00u32..0xD7A4u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
    }
    for cp in 0xFF01u32..0xFF61u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
    }
    for cp in 0x1F600u32..0x1F650u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
    }
    for cp in 0x1F680u32..0x1F6C6u32 {
        assert!(char_width(cp, Encoding::Utf8) == 2 && !is_word_space(cp));
    }
    for cp in 0x0620u32..0x064Bu32 {
        assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
    }
    for cp in 0x0904u32..0x093Au32 {
        assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
    }
    for cp in 0x2010u32..0x2028u32 {
        assert!(char_width(cp, Encoding::Utf8) == 1 && !is_word_space(cp));
    }
}

#[test]
fn chars_only_simd_validator_matches_scalar_step_across_4_kib_span_ascii_skip_and_invalid_prefix_edges()
 {
    let cm: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let lwc: Wants = Wants::STANDARD;
    let all: Wants = all_wants();

    // Invalid lead at offset 0 followed by ASCII then stray continuation (must not leak via p2/p3).
    let prefixes: Vec<Vec<u8>> = vec![
        vec![0xf0u8, 0x20u8, 0x20u8, 0x80u8],
        vec![0xe0u8, 0x20u8, 0x80u8, 0x20u8],
        vec![0xc2u8, 0x80u8, 0x80u8],
        vec![0xf5u8, 0x20u8, 0x80u8],
    ];
    for prefix in prefixes.clone() {
        let mut d: Vec<u8> = vec![];
        for b in prefix {
            d.push(b)
        }
        for _i in 0..128 {
            d.push(b'a')
        }
        let v: &[u8] = &d;
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
        assert!(counts_bytes(v, all, Encoding::Utf8).chars == want.chars);
    }

    // Truncated lead right before a 4096-byte boundary followed by pure ASCII (must not skip via ASCII fast path).
    for lead_len in [1, 2, 3] {
        let mut d: Vec<u8> = vec![];
        // First 3 bytes are stepped; place 'é' inside the next 64 bytes so scan_chars_only's
        // ASCII skip enters the 4096-byte span instead of jumping straight to the truncated lead.
        d.push(0xc3u8);
        d.push(0xa9u8);
        d.push(b'x');
        d.push(0xc3u8);
        d.push(0xa9u8);
        while d.len() < 4099 - lead_len {
            d.push(b'a')
        }
        if lead_len == 1 {
            d.push(0xe0u8);
        } else if lead_len == 2 {
            d.push(0xe0u8);
            d.push(0xa0u8);
        } else {
            d.push(0xf0u8);
            d.push(0x9fu8);
            d.push(0x98u8);
        }
        for _i in 0..256 {
            d.push(b'z')
        }
        let v: &[u8] = &d;
        let want: Counts = ref_counts(v, cm, Encoding::Utf8);
        assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
    }

    // Restricted second-byte pairs, overlongs, surrogates, and Linux extended sequences across 4 KiB span boundary.
    let probes: Vec<Vec<u8>> = vec![
        vec![0xc0u8, 0x80u8],
        vec![0xc1u8, 0xbfu8],
        vec![0xe0u8, 0x9fu8, 0xbfu8],
        vec![0xe0u8, 0xa0u8, 0x80u8],
        vec![0xedu8, 0x9fu8, 0xbfu8],
        vec![0xedu8, 0xa0u8, 0x80u8],
        vec![0xf0u8, 0x8fu8, 0xbfu8, 0xbfu8],
        vec![0xf0u8, 0x90u8, 0x80u8, 0x80u8],
        vec![0xf4u8, 0x8fu8, 0xbfu8, 0xbfu8],
        vec![0xf4u8, 0x90u8, 0x80u8, 0x80u8],
        vec![0xf8u8, 0x88u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xfcu8, 0x84u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xffu8],
    ];
    for pi in 0..probes.len() {
        let p: &[u8] = &probes[pi];
        for off in [
            0, 1, 2, 31, 32, 33, 62, 63, 64, 4096, 4097, 4098, 4099, 4100,
        ] {
            let mut d: Vec<u8> = vec![];
            // Include a 2-byte UTF-8 char at the end so std.bytes.is_ascii returns false, and
            // inside the first 64 bytes after the 3-byte prologue so the 4 KiB span is entered.
            for _i in 0..off {
                d.push(b'a')
            }
            if off >= 5 {
                d[3] = 0xc3u8;
                d[4] = 0xa9u8
            }
            for bi in 0..p.len() {
                d.push(p[bi])
            }
            for _i in 0..80 {
                d.push(b'b')
            }
            d.push(0xc3u8);
            d.push(0xa9u8);
            let v: &[u8] = &d;
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
            assert!(counts_bytes(v, lwc, Encoding::Utf8).words == want.words);
            let ga: Counts = counts_bytes(v, all, Encoding::Utf8);
            assert!(
                ga.chars == want.chars && ga.words == want.words && ga.max_line == want.max_line
            );
        }
    }

    // Scattered invalid bytes inside a 9 KiB valid UTF-8 stream (exercises 4 KiB recovery + resume).
    let mut big: Vec<u8> = vec![];
    let pat: Vec<u8> = "café日本語नमस्ते🚀".as_bytes().to_vec();
    while big.len() < 9216 {
        for b in pat.clone() {
            big.push(b)
        }
        if (big.len() & 1023) < 32 {
            big.push(0xffu8);
            big.push(0x80u8)
        }
    }
    let bv: &[u8] = &big;
    let bwant: Counts = ref_counts(bv, all, Encoding::Utf8);
    assert!(counts_bytes(bv, cm, Encoding::Utf8).chars == bwant.chars);
    let blwc: Counts = counts_bytes(bv, lwc, Encoding::Utf8);
    assert!(blwc.words == bwant.words && blwc.lines == bwant.lines);
    let ball: Counts = counts_bytes(bv, all, Encoding::Utf8);
    assert!(
        ball.chars == bwant.chars && ball.words == bwant.words && ball.max_line == bwant.max_line
    );
}

#[test]
fn branchless_wide_space_bytes_matches_scalar_step_on_unicode_spaces_and_near_misses() {
    let all: Wants = all_wants();
    let sample: &str = "a\u{00a0}b\u{0085}c\u{00a1}d\u{1680}e\u{1681}f\u{2000}g\u{2007}h\u{200a}i\u{200b}j\u{2028}k\u{2029}l\u{202f}m\u{205f}n\u{2060}o\u{3000}p\u{3001}q\u{3002}r\u{3042}s\u{30a2}t\n";
    let raw: Vec<u8> = sample.as_bytes().to_vec();
    for pad in 0..64 {
        let mut d: Vec<u8> = vec![];
        for _i in 0..pad {
            d.push(b'x')
        }
        for b in raw.clone() {
            d.push(b)
        }
        for _i in 0..64 {
            d.push(b'y')
        }
        let v: &[u8] = &d;
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        let got: Counts = counts_bytes(v, all, Encoding::Utf8);
        let gw: Counts = counts_bytes(v, Wants::STANDARD, Encoding::Utf8);
        assert!(gw.words == want.words && gw.lines == want.lines);
        assert!(
            got.words == want.words && got.chars == want.chars && got.max_line == want.max_line
        );
    }
}

#[test]
fn batched_newline_counter_matches_exact_counts_across_128_byte_and_255_group_boundaries() {
    let lw: Wants = Wants {
        lines: true,
        words: false,
        bytes: true,
        chars: false,
        max_line: false,
    };
    let lo: Wants = Wants {
        lines: true,
        words: false,
        bytes: false,
        chars: false,
        max_line: false,
    };
    // All-newline buffers test the worst case where every u8 lane hits 255 before widening.
    let batch: usize = 255 * 128;
    let sizes: [usize; 9] = [0, 1, 15, 16, 127, 128, 129, batch, batch + 1];
    for sz in sizes {
        let all_nl: Vec<u8> = vec![10u8; sz];
        let got: Counts = counts_bytes(&all_nl, lw, Encoding::Utf8);
        assert!(got.lines == sz && got.bytes == sz);
        assert!(counts_bytes(&all_nl, lo, Encoding::Utf8).lines == sz);
        let no_nl: Vec<u8> = vec![b'a'; sz];
        let z: Counts = counts_bytes(&no_nl, lw, Encoding::Single);
        assert!(z.lines == 0 && z.bytes == sz);
    }
    let multi_len: usize = 2 * batch + 193;
    let multi: Vec<u8> = vec![10u8; multi_len];
    assert!(counts_bytes(&multi, lw, Encoding::Utf8).lines == multi_len);

    // Exercise every lane offset across both 64-byte accumulators and the tail.
    let mut probe: Vec<u8> = vec![b'x'; 256];
    for pos in 0..128 {
        probe[pos] = 10u8;
        assert!(counts_bytes(&probe, lw, Encoding::Utf8).lines == 1);
        probe[pos] = b'x';
    }
    let mut edge: Vec<u8> = vec![b'x'; batch + 128];
    let marks: [usize; 6] = [0, 127, 128, batch - 1, batch, batch + 127];
    for m in marks {
        edge[m] = 10u8
    }
    assert!(counts_bytes(&edge, lw, Encoding::Utf8).lines == 6);
}

#[test]
fn fast_utf8_width_matches_char_width_across_all_fast_pathed_unicode_blocks() {
    for cp in 0u32..0x3100u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0x4000u32..0xa000u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0xac00u32..0xd7a4u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0xfe00u32..0xfe10u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0xff01u32..0xff61u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0x1f300u32..0x1fb00u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    assert!(fast_utf8_width(0x110000u32) == 0);
    assert!(fast_utf8_width(0x7fffffffu32) == 0);
}

#[test]
fn unvalidated_utf_8_word_fast_path_never_treats_e2_80_80_or_e2_81_80_as_space() {
    let lwc: Wants = Wants::STANDARD;
    let w_only: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    let all: Wants = all_wants();
    // Build a buffer spanning multiple 64-byte blocks with E2 80 b and E2 81 b for every b in 0..256 at lane offsets 30, 61, 62, 63.
    for pad in [0, 1, 30, 31, 61, 62, 63] {
        let mut d: Vec<u8> = vec![];
        for _i in 0..pad {
            d.push(b'a')
        }
        for b in 0u32..256u32 {
            d.push(b'x');
            d.push(0xe2u8);
            d.push(0x80u8);
            d.push(b as u8);
            d.push(b'y');
            d.push(b' ');
            d.push(b'x');
            d.push(0xe2u8);
            d.push(0x81u8);
            d.push(b as u8);
            d.push(b'y');
            d.push(b' ');
        }
        for _i in 0..80 {
            d.push(b'z')
        }
        let v: &[u8] = &d;
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        let glwc: Counts = counts_bytes(v, lwc, Encoding::Utf8);
        let gw: Counts = counts_bytes(v, w_only, Encoding::Utf8);
        let gall: Counts = counts_bytes(v, all, Encoding::Utf8);
        assert!(glwc.words == want.words && glwc.lines == want.lines);
        assert!(gw.words == want.words);
        assert!(
            gall.words == want.words && gall.chars == want.chars && gall.max_line == want.max_line
        );
    }
}

#[test]
fn unicode_whitespace_invalid_utf_8_and_wide_chars_across_lane_31_32_63_64_and_chunk_boundaries() {
    let all: Wants = all_wants();
    let lwc: Wants = Wants::STANDARD;
    let cm: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let ml: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let seqs: Vec<Vec<u8>> = vec![
        vec![0xc2u8, 0xa0u8],
        vec![0xc2u8, 0x20u8],
        vec![0xe1u8, 0x9au8, 0x80u8],
        vec![0xe1u8, 0x9au8, 0x00u8],
        vec![0xe2u8, 0x80u8, 0x80u8],
        vec![0xe2u8, 0x80u8, 0x8au8],
        vec![0xe2u8, 0x80u8, 0x00u8],
        vec![0xe2u8, 0x80u8, 0x0au8],
        vec![0xe2u8, 0x80u8, 0xa8u8],
        vec![0xe2u8, 0x80u8, 0xafu8],
        vec![0xe2u8, 0x81u8, 0x9fu8],
        vec![0xe2u8, 0x81u8, 0xa0u8],
        vec![0xe3u8, 0x80u8, 0x80u8],
        vec![0xe3u8, 0x80u8, 0x00u8],
        vec![0xe3u8, 0x81u8, 0x82u8],
        vec![0xe3u8, 0x82u8, 0x99u8],
        vec![0xe0u8, 0xa4u8, 0x95u8],
        vec![0xe0u8, 0xa4u8, 0xbcu8],
        vec![0xe0u8, 0xa5u8, 0x8du8],
        vec![0xf0u8, 0x9fu8, 0x9au8, 0x80u8],
        vec![0xe2u8, 0x98u8, 0x95u8],
        vec![0xefu8, 0xb8u8, 0x8fu8],
        vec![0xccu8, 0x81u8],
        vec![0xc0u8, 0x80u8],
        vec![0xedu8, 0xa0u8, 0x80u8],
        vec![0xf4u8, 0x90u8, 0x80u8, 0x80u8],
        vec![0xfcu8, 0x84u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xffu8],
    ];
    for si in 0..seqs.len() {
        let sq: &[u8] = &seqs[si];
        for off in [29, 30, 31, 32, 33, 60, 61, 62, 63, 64, 65, 66] {
            let mut d: Vec<u8> = vec![];
            for _i in 0..off {
                d.push(b'a')
            }
            for bi in 0..sq.len() {
                d.push(sq[bi])
            }
            for _i in 0..70 {
                d.push(b'b')
            }
            let v: &[u8] = &d;
            let want: Counts = ref_counts(v, all, Encoding::Utf8);
            assert!(counts_bytes(v, lwc, Encoding::Utf8).words == want.words);
            assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
            assert!(counts_bytes(v, ml, Encoding::Utf8).max_line == want.max_line);
            let ga: Counts = counts_bytes(v, all, Encoding::Utf8);
            assert!(
                ga.lines == want.lines
                    && ga.words == want.words
                    && ga.chars == want.chars
                    && ga.max_line == want.max_line
            );
            // Split right inside the sequence as two streaming chunks.
            for cut in off..off + sq.len() + 1 {
                if cut > v.len() {
                    break;
                }
                let mut c_lwc: Counts = Counts::new(Encoding::Utf8);
                scan(&mut c_lwc, &v[0..cut], lwc);
                scan(&mut c_lwc, &v[cut..v.len()], lwc);
                let f_lwc: Counts = finish(&mut c_lwc, lwc);
                assert!(f_lwc.words == want.words && f_lwc.lines == want.lines);
                let mut c_cm: Counts = Counts::new(Encoding::Utf8);
                scan(&mut c_cm, &v[0..cut], cm);
                scan(&mut c_cm, &v[cut..v.len()], cm);
                assert!(finish(&mut c_cm, cm).chars == want.chars);
                let mut c_ml: Counts = Counts::new(Encoding::Utf8);
                scan(&mut c_ml, &v[0..cut], ml);
                scan(&mut c_ml, &v[cut..v.len()], ml);
                assert!(finish(&mut c_ml, ml).max_line == want.max_line);
                let mut c_all: Counts = Counts::new(Encoding::Utf8);
                scan(&mut c_all, &v[0..cut], all);
                scan(&mut c_all, &v[cut..v.len()], all);
                let f_all: Counts = finish(&mut c_all, all);
                assert!(
                    f_all.lines == want.lines
                        && f_all.words == want.words
                        && f_all.chars == want.chars
                        && f_all.max_line == want.max_line
                );
            }
        }
    }
    // Single-byte locale: 0..200 plus 0xA0 and 0x0A swept across lane 31/32 and 63/64.
    let mut sb: Vec<u8> = vec![];
    for i in 0..200 {
        sb.push((i & 255) as u8)
    }
    let sv: &[u8] = &sb;
    let sw: Counts = ref_counts(sv, all, Encoding::Single);
    let sg: Counts = counts_bytes(sv, lwc, Encoding::Single);
    let sga: Counts = counts_bytes(sv, all, Encoding::Single);
    assert!(sg.words == sw.words && sg.lines == sw.lines);
    assert!(
        sga.words == sw.words
            && sga.lines == sw.lines
            && sga.chars == sw.chars
            && sga.max_line == sw.max_line
    );
    for tok in [0xa0u8, 0x0au8] {
        for off in [29, 30, 31, 32, 33, 60, 61, 62, 63, 64, 65, 66] {
            let mut sd: Vec<u8> = vec![];
            for _i in 0..off {
                sd.push(b'a')
            }
            sd.push(tok);
            for _i in 0..70 {
                sd.push(b'b')
            }
            let sp: &[u8] = &sd;
            let spw: Counts = ref_counts(sp, all, Encoding::Single);
            let spl: Counts = counts_bytes(sp, lwc, Encoding::Single);
            let spm: Counts = counts_bytes(sp, ml, Encoding::Single);
            let spa: Counts = counts_bytes(sp, all, Encoding::Single);
            assert!(spl.words == spw.words && spl.lines == spw.lines);
            assert!(spm.max_line == spw.max_line);
            assert!(
                spa.words == spw.words
                    && spa.lines == spw.lines
                    && spa.chars == spw.chars
                    && spa.max_line == spw.max_line
            );
        }
    }
}

#[test]
fn scan_chars_only_matches_ref_counts_across_utf8_span_max_8160_boundary() {
    let all: Wants = all_wants();
    let cm: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    // Saturate u8 lane counters (255 scalar starts per lane over 8160 B) without tripping the 64 B ASCII fast path.
    let mut raw: Vec<u8> = vec![];
    for _blk in 0..520 {
        for _i in 0..30 {
            raw.push(b'a')
        }
        raw.push(0xc3u8);
        raw.push(0xa9u8);
    }
    let full: &[u8] = &raw;
    for ln in [
        8158, 8159, 8160, 8161, 8162, 8163, 8164, 8165, 8192, 16320, 16323, 16326,
    ] {
        let v: &[u8] = &full[0..ln];
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
    }
    // 3-byte UTF-8 pattern spanning 8160 B and invalid byte right at 8160..=8165.
    let mut u3: Vec<u8> = vec![];
    for _i in 0..2740 {
        u3.push(0xe3u8);
        u3.push(0x81u8);
        u3.push(0x82u8);
    }
    let u3v: &[u8] = &u3;
    for ln in [8159, 8160, 8161, 8162, 8163, 8164, 8165, 8166] {
        let v: &[u8] = &u3v[0..ln];
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
    }
    for bad in [8159, 8160, 8161, 8162, 8163, 8164, 8165] {
        let mut d: Vec<u8> = vec![];
        for i in 0..8200 {
            d.push(if i == bad { 0xffu8 } else { full[i] });
        }
        let v: &[u8] = &d;
        let want: Counts = ref_counts(v, all, Encoding::Utf8);
        assert!(counts_bytes(v, cm, Encoding::Utf8).chars == want.chars);
    }
}

#[test]
fn restricted_utf_8_leads_aborted_by_ascii_never_leave_stale_continuation_bounds_across_chunks() {
    let m_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let lm: Wants = Wants {
        lines: true,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let cm: Wants = Wants {
        lines: false,
        words: false,
        bytes: true,
        chars: true,
        max_line: false,
    };
    let lcm: Wants = Wants {
        lines: true,
        words: false,
        bytes: true,
        chars: true,
        max_line: false,
    };
    let all: Wants = all_wants();
    // Minimal 2-chunk repros entering scan_chars_only's tail step() directly.
    let ed_a: Vec<u8> = vec![0x61u8, 0x61, 0x61, 0xed, 0x0a];
    let ed_b: Vec<u8> = vec![0xc3u8, 0xa9];
    let mut c_ed: Counts = Counts::new(Encoding::Utf8);
    scan(&mut c_ed, &ed_a, m_only);
    assert!(c_ed.need == 0u8 && c_ed.lo == 128u8 && c_ed.hi == 191u8);
    scan(&mut c_ed, &ed_b, m_only);
    assert!(finish(&mut c_ed, m_only).chars == 5);
    let e0_a: Vec<u8> = vec![0x61u8, 0x61, 0x61, 0xe0, 0x0a];
    let e0_b: Vec<u8> = vec![0xc3u8, 0x80];
    let mut c_e0: Counts = Counts::new(Encoding::Utf8);
    scan(&mut c_e0, &e0_a, m_only);
    assert!(c_e0.need == 0u8 && c_e0.lo == 128u8 && c_e0.hi == 191u8);
    scan(&mut c_e0, &e0_b, m_only);
    assert!(finish(&mut c_e0, m_only).chars == 5);
    let leads: Vec<u8> = vec![0xe0u8, 0xed, 0xf0, 0xf4, 0xf8, 0xfc];
    let aborts: Vec<u8> = vec![0x09u8, 0x0a, 0x0c, 0x0d, 0x20, 0x61];
    let nexts: Vec<Vec<u8>> = vec![
        vec![0xc3u8, 0xa9u8],
        vec![0xc3u8, 0x80u8],
        vec![0xe3u8, 0x81u8, 0x82u8],
    ];
    let wants_list: Vec<Wants> = vec![m_only, lm, cm, lcm];
    let mut mid_ascii: Vec<u8> = vec![];
    for _i in 0..99 {
        mid_ascii.push(b'a')
    }
    let mid_v: &[u8] = &mid_ascii;
    for li in 0..leads.len() {
        let lead: u8 = leads[li];
        for ai in 0..aborts.len() {
            let ab: u8 = aborts[ai];
            for ni in 0..nexts.len() {
                let nxt: &[u8] = &nexts[ni];
                for prefix_len in [3, 35] {
                    for trail_len in [0, 10] {
                        let mut c1: Vec<u8> = vec![];
                        for _i in 0..prefix_len {
                            c1.push(b'a')
                        }
                        c1.push(lead);
                        c1.push(ab);
                        for _i in 0..trail_len {
                            c1.push(b'a')
                        }
                        let c1v: &[u8] = &c1;
                        let mut whole2: Vec<u8> = vec![];
                        for i in 0..c1v.len() {
                            whole2.push(c1v[i])
                        }
                        for i in 0..nxt.len() {
                            whole2.push(nxt[i])
                        }
                        let want2: Counts = ref_counts(&whole2, all, Encoding::Utf8);
                        let mut whole3: Vec<u8> = vec![];
                        for i in 0..c1v.len() {
                            whole3.push(c1v[i])
                        }
                        for i in 0..mid_v.len() {
                            whole3.push(mid_v[i])
                        }
                        for i in 0..nxt.len() {
                            whole3.push(nxt[i])
                        }
                        let want3: Counts = ref_counts(&whole3, all, Encoding::Utf8);
                        for wi in 0..wants_list.len() {
                            let w: Wants = wants_list[wi];
                            let mut s2: Counts = Counts::new(Encoding::Utf8);
                            scan(&mut s2, c1v, w);
                            assert!(s2.need == 0u8 && s2.lo == 128u8 && s2.hi == 191u8);
                            scan(&mut s2, nxt, w);
                            let f2: Counts = finish(&mut s2, w);
                            assert!(f2.chars == want2.chars);
                            if w.lines {
                                assert!(f2.lines == want2.lines);
                            }
                            if w.bytes {
                                assert!(f2.bytes == want2.bytes);
                            }
                            let mut s3: Counts = Counts::new(Encoding::Utf8);
                            scan(&mut s3, c1v, w);
                            scan(&mut s3, mid_v, w);
                            assert!(s3.need == 0u8 && s3.lo == 128u8 && s3.hi == 191u8);
                            scan(&mut s3, nxt, w);
                            let f3: Counts = finish(&mut s3, w);
                            assert!(f3.chars == want3.chars);
                            if w.lines {
                                assert!(f3.lines == want3.lines);
                            }
                            if w.bytes {
                                assert!(f3.bytes == want3.bytes);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn fast_utf8_width_matches_char_width_across_all_unicode_scalar_values() {
    for cp in 0u32..0xd800u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0xd800u32..0xe000u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0xe000u32..0x110000u32 {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
    for cp in [
        0x110000u32,
        0x1fffffu32,
        0x3ffffffu32,
        0x7fffffffu32,
        0xffffffffu32,
    ] {
        assert!(fast_utf8_width(cp) == char_width(cp, Encoding::Utf8));
    }
}

#[test]
fn scan_chars_only_matches_ref_counts_across_utf8_span_max_16320_boundary() {
    let m_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let lcm: Wants = Wants {
        lines: true,
        words: false,
        bytes: true,
        chars: true,
        max_line: false,
    };
    // Build lane-saturating 30-ASCII + 2-byte UTF-8 (32 B) blocks past 2 * UTF8_SPAN_MAX (32640).
    let mut base: Vec<u8> = vec![];
    for _i in 0..1030 {
        for _j in 0..30 {
            base.push(b'a')
        }
        base.push(0xc3u8);
        base.push(0xa9u8);
    }
    let bv: &[u8] = &base;
    for sz in [
        16318, 16319, 16320, 16321, 16323, 16324, 16326, 32639, 32640, 32641, 32643,
    ] {
        let sub: &[u8] = &bv[0..sz];
        let want: Counts = ref_counts(sub, lcm, Encoding::Utf8);
        let got_m: Counts = counts_bytes(sub, m_only, Encoding::Utf8);
        assert!(got_m.chars == want.chars);
        let got_lcm: Counts = counts_bytes(sub, lcm, Encoding::Utf8);
        assert!(
            got_lcm.chars == want.chars
                && got_lcm.lines == want.lines
                && got_lcm.bytes == want.bytes
        );
    }
    // Inject invalid byte 0xFF at offsets straddling 16320..=16326.
    for pos in [16319, 16320, 16321, 16322, 16323, 16324, 16325, 16326] {
        let mut changed: Vec<u8> = vec![];
        for i in 0..16500 {
            changed.push(if i == pos { 0xffu8 } else { bv[i] })
        }
        let mv: &[u8] = &changed;
        let want: Counts = ref_counts(mv, m_only, Encoding::Utf8);
        let got: Counts = counts_bytes(mv, m_only, Encoding::Utf8);
        assert!(got.chars == want.chars);
    }
}

#[test]
fn count_utf8_chars_simd_guards_degenerate_bounds_and_matches_step_on_1_6_byte_sequences() {
    let empty: Vec<u8> = vec![];
    assert!(count_utf8_chars_simd(&empty, 0, 0) == (0, 0));
    assert!(count_utf8_chars_simd(&empty, 10, 20) == (10, 0));
    let mut short71: Vec<u8> = vec![];
    for _i in 0..71 {
        short71.push(b'a')
    }
    assert!(count_utf8_chars_simd(&short71, 0, 71) == (0, 0));
    let mut ok128: Vec<u8> = vec![];
    for _i in 0..128 {
        ok128.push(b'a')
    }
    assert!(count_utf8_chars_simd(&ok128, 128, 200) == (128, 0));
    assert!(count_utf8_chars_simd(&ok128, 50, 50) == (50, 0));
    assert!(count_utf8_chars_simd(&ok128, 50, 100) == (50, 0));
    // Sweep 2..6-byte valid, overlong, surrogate, and truncated sequences across offsets 58..=68.
    let seqs: Vec<Vec<u8>> = vec![
        vec![0xc1u8, 0xbfu8],
        vec![0xc2u8, 0x80u8],
        vec![0xc3u8, 0xa9u8],
        vec![0xe0u8, 0x9fu8, 0x80u8],
        vec![0xe0u8, 0xa0u8, 0x80u8],
        vec![0xedu8, 0x9fu8, 0xbfu8],
        vec![0xedu8, 0xa0u8, 0x80u8],
        vec![0xf0u8, 0x8fu8, 0x80u8, 0x80u8],
        vec![0xf0u8, 0x90u8, 0x80u8, 0x80u8],
        vec![0xf4u8, 0x8fu8, 0xbfu8, 0xbfu8],
        vec![0xf4u8, 0x90u8, 0x80u8, 0x80u8],
        vec![0xf7u8, 0xbfu8, 0xbfu8, 0xbfu8],
        vec![0xf8u8, 0x87u8, 0xbfu8, 0xbfu8, 0xbfu8],
        vec![0xf8u8, 0x88u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xfbu8, 0xbfu8, 0xbfu8, 0xbfu8, 0xbfu8],
        vec![0xfcu8, 0x83u8, 0xbfu8, 0xbfu8, 0xbfu8, 0xbfu8],
        vec![0xfcu8, 0x84u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xfdu8, 0xbfu8, 0xbfu8, 0xbfu8, 0xbfu8, 0xbfu8],
        vec![0xfeu8, 0x80u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xffu8],
        vec![0x80u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8, 0x80u8],
        vec![0xf0u8, 0x9fu8, 0x98u8, 0x41u8],
        vec![0xf8u8, 0x88u8, 0x80u8, 0x41u8],
    ];
    let m_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    for si in 0..seqs.len() {
        let sq: &[u8] = &seqs[si];
        for off in 58..69 {
            let mut buf: Vec<u8> = vec![];
            for _i in 0..260 {
                buf.push(b'x')
            }
            buf[0] = 0xffu8;
            buf[10] = 0xffu8;
            for k in 0..sq.len() {
                buf[off + k] = sq[k]
            }
            let bv: &[u8] = &buf;
            let want: Counts = ref_counts(bv, m_only, Encoding::Utf8);
            let got: Counts = counts_bytes(bv, m_only, Encoding::Utf8);
            assert!(
                got.chars == want.chars && got.need == 0u8 && got.lo == 128u8 && got.hi == 191u8
            );
            // Also verify direct chunk-split right inside the sequence.
            for cut in [off, off + 1, off + 2] {
                let mut c: Counts = Counts::new(Encoding::Utf8);
                scan(&mut c, &bv[0..cut], m_only);
                scan(&mut c, &bv[cut..bv.len()], m_only);
                let fin: Counts = finish(&mut c, m_only);
                assert!(
                    fin.chars == want.chars
                        && fin.need == 0u8
                        && fin.lo == 128u8
                        && fin.hi == 191u8
                );
            }
        }
    }
}

#[test]
fn scan_max_line_utf8_only_and_invalid_simd_path_match_ref_counts_across_all_new_simd_ranges() {
    let l_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let all: Wants = all_wants();
    // Degenerate guards for scan_max_line_utf8_invalid and resolve_hard_max_line64.
    let empty: Vec<u8> = vec![];
    let mut lp0: usize = 3;
    let mut ml0: usize = 5;
    assert!(scan_max_line_utf8_invalid(&empty, 0, 0, &mut lp0, &mut ml0) == 0);
    assert!(lp0 == 3 && ml0 == 5);
    let mut w1z: usize = 0;
    let mut w2z: usize = 0;
    resolve_hard_max_line64(&empty, 0, 1, &mut w1z, &mut w2z);
    assert!(w1z == 0 && w2z == 0);
    // Sample every new SIMD width-classification range and boundary + invalid bytes.
    let samples: Vec<Vec<u8>> = vec![
        vec![0xc2u8, 0x80u8],
        vec![0xc2u8, 0x9fu8],
        vec![0xc2u8, 0xa0u8],
        vec![0xc2u8, 0xa1u8],
        vec![0xc2u8, 0xbfu8],
        vec![0xcdu8, 0x80u8],
        vec![0xcdu8, 0xafu8],
        vec![0xcdu8, 0xb0u8],
        vec![0xd7u8, 0x90u8],
        vec![0xd7u8, 0xaau8],
        vec![0xd7u8, 0xabu8],
        vec![0xd8u8, 0x9fu8],
        vec![0xd8u8, 0xa0u8],
        vec![0xd8u8, 0xbfu8],
        vec![0xd9u8, 0x80u8],
        vec![0xd9u8, 0x8au8],
        vec![0xd9u8, 0x8bu8],
        vec![0xe2u8, 0x80u8, 0x80u8],
        vec![0xe2u8, 0x80u8, 0x8au8],
        vec![0xe2u8, 0x80u8, 0x8bu8],
        vec![0xe2u8, 0x80u8, 0x8fu8],
        vec![0xe2u8, 0x80u8, 0x90u8],
        vec![0xe2u8, 0x80u8, 0xa7u8],
        vec![0xe2u8, 0x80u8, 0xa8u8],
        vec![0xe2u8, 0x80u8, 0xaeu8],
        vec![0xe2u8, 0x80u8, 0xafu8],
        vec![0xe2u8, 0x80u8, 0xbfu8],
        vec![0xe2u8, 0x82u8, 0xacu8],
        vec![0xe2u8, 0x84u8, 0xa2u8],
        vec![0xe2u8, 0x8bu8, 0xbfu8],
        vec![0xe2u8, 0x94u8, 0x80u8],
        vec![0xe2u8, 0x96u8, 0xbfu8],
        vec![0xe3u8, 0x80u8, 0x80u8],
        vec![0xe3u8, 0x80u8, 0x81u8],
        vec![0xe3u8, 0x80u8, 0xa9u8],
        vec![0xe3u8, 0x80u8, 0xaau8],
        vec![0xe3u8, 0x80u8, 0xaeu8],
        vec![0xe3u8, 0x80u8, 0xbeu8],
        vec![0xe3u8, 0x80u8, 0xbfu8],
        vec![0xefu8, 0xb8u8, 0x80u8],
        vec![0xefu8, 0xb8u8, 0x8fu8],
        vec![0xefu8, 0xb8u8, 0x90u8],
        vec![0xefu8, 0xbcu8, 0x81u8],
        vec![0xefu8, 0xbcu8, 0xbfu8],
        vec![0xefu8, 0xbdu8, 0x80u8],
        vec![0xefu8, 0xbdu8, 0xa0u8],
        vec![0xefu8, 0xbdu8, 0xa1u8],
        vec![0xf0u8, 0x9fu8, 0x98u8, 0x80u8],
        vec![0xf0u8, 0x9fu8, 0x99u8, 0x8fu8],
        vec![0xf0u8, 0x9fu8, 0x99u8, 0x90u8],
        vec![0xf0u8, 0x9fu8, 0xa6u8, 0x80u8],
        vec![0xf0u8, 0x9fu8, 0xa7u8, 0xbfu8],
    ];
    for si in 0..samples.len() {
        let sq: &[u8] = &samples[si];
        for off in [60, 61, 62, 63, 64] {
            // Pure valid buffer
            let mut vbuf: Vec<u8> = vec![];
            for _i in 0..140 {
                vbuf.push(b'a')
            }
            for k in 0..sq.len() {
                vbuf[off + k] = sq[k]
            }
            vbuf[100] = b'\n';
            let vv: &[u8] = &vbuf;
            let want_v: Counts = ref_counts(vv, all, Encoding::Utf8);
            assert!(counts_bytes(vv, l_only, Encoding::Utf8).max_line == want_v.max_line);
            let got_va: Counts = counts_bytes(vv, all, Encoding::Utf8);
            assert!(
                got_va.max_line == want_v.max_line
                    && got_va.words == want_v.words
                    && got_va.chars == want_v.chars
                    && got_va.lines == want_v.lines
            );
            // Invalid-prefixed buffer triggering scan_max_line_utf8_invalid (including tab/CR/FF + 5-byte seq)
            let mut ibuf: Vec<u8> = vec![];
            for _i in 0..200 {
                ibuf.push(b'b')
            }
            ibuf[2] = 0xffu8;
            ibuf[5] = b'\t';
            ibuf[20] = 0xf8u8;
            ibuf[21] = 0x88u8;
            ibuf[22] = 0x80u8;
            ibuf[23] = 0x80u8;
            ibuf[24] = 0x80u8;
            ibuf[30] = 12u8;
            for k in 0..sq.len() {
                ibuf[off + k] = sq[k]
            }
            ibuf[90] = b'\r';
            let iv: &[u8] = &ibuf;
            let want_i: Counts = ref_counts(iv, all, Encoding::Utf8);
            assert!(counts_bytes(iv, l_only, Encoding::Utf8).max_line == want_i.max_line);
            let got_ia: Counts = counts_bytes(iv, all, Encoding::Utf8);
            assert!(
                got_ia.max_line == want_i.max_line
                    && got_ia.words == want_i.words
                    && got_ia.chars == want_i.chars
            );
        }
    }
}

fn ref_word_starts(wm: usize, len: usize, prev_word: usize) -> (usize, usize) {
    let mut prev: usize = prev_word & 1;
    let mut starts: usize = 0;
    let mut i: usize = 0;
    while i < len {
        let cur: usize = (wm >> i) & 1;
        if cur == 1 && prev == 0 {
            starts += 1
        }
        prev = cur;
        i += 1;
    }
    (starts, prev)
}

#[test]
fn shared_count_word_starts_handles_empty_partial_full_and_split_spans() {
    let masks: [usize; 8] = [
        0,
        usize::MAX,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
        0x8000_0000_0000_0001,
        0x0000_0001_8000_0000,
        0xc003_00f0_0f00_300c,
        0x1234_5678_9abc_def0,
    ];
    for mi in 0..8 {
        let wm: usize = masks[mi];
        for prev in 0..2 {
            let (e_s, e_p): (usize, usize) = count_word_starts(wm, 0, prev);
            assert!(e_s == 0 && e_p == prev);
            for len in 0..65 {
                let (gs, gp): (usize, usize) = count_word_starts(wm, len, prev);
                let (rs, rp): (usize, usize) = ref_word_starts(wm, len, prev);
                assert!(gs == rs && gp == rp);
                let (rs2, rp2): (usize, usize) =
                    count_word_starts(if len < 64 { wm >> len } else { 0 }, 64 - len, gp);
                let (fs, fp): (usize, usize) = count_word_starts(wm, 64, prev);
                assert!(gs + rs2 == fs && rp2 == fp);
            }
        }
    }
    // High bits in `prev_word` overlapping set lanes of `wm` (including `len == 0`) are masked to bit 0.
    let dirty_prevs: [usize; 6] = [2, 3, 4, 5, 0xffff_ffff_ffff_fffe, usize::MAX];
    let overlap_masks: [usize; 6] = [0x00, 0x02, 0x05, 0x07, 0x15, 0x5555_5555_5555_5555];
    let overlap_lens: [usize; 5] = [0, 1, 3, 5, 64];
    for pi in 0..6 {
        let dirty: usize = dirty_prevs[pi];
        let bit0: usize = dirty & 1;
        for mi in 0..6 {
            let wm: usize = overlap_masks[mi];
            let (zs, zp): (usize, usize) = count_word_starts(wm, 0, dirty);
            assert!(zs == 0 && zp == bit0);
            for li in 0..5 {
                let len: usize = overlap_lens[li];
                let (gs, gp): (usize, usize) = count_word_starts(wm, len, dirty);
                let (rs, rp): (usize, usize) = ref_word_starts(wm, len, dirty);
                assert!(gs == rs && gp == rp);
            }
        }
    }

    // Empty intermediate chunks preserve `in_word` across all word scanners (including max-line).
    let sample: &[u8] = b"alpha beta\tgamma\ndelta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi chi psi omega\n\xc2\xa0tail\xe3\x80\x80end";
    let wants_list: [Wants; 6] = [
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        },
        Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        },
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: true,
            max_line: false,
        },
        Wants {
            lines: true,
            words: true,
            bytes: false,
            chars: true,
            max_line: false,
        },
        Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: true,
        },
        all_wants(),
    ];
    let sizes: [usize; 8] = [1, 2, 7, 31, 32, 63, 64, 65];
    for wi in 0..6 {
        let w: Wants = wants_list[wi];
        let ref_u: Counts = ref_counts(sample, w, Encoding::Utf8);
        let ref_s: Counts = ref_counts(sample, w, Encoding::Single);
        for si in 0..8 {
            let sz: usize = sizes[si];
            let mut cu: Counts = Counts::new(Encoding::Utf8);
            let mut cs: Counts = Counts::new(Encoding::Single);
            let mut at: usize = 0;
            while at < sample.len() {
                let end: usize = if sample.len() - at < sz {
                    sample.len()
                } else {
                    at + sz
                };
                scan(&mut cu, b"", w);
                scan(&mut cu, &sample[at..end], w);
                scan(&mut cs, b"", w);
                scan(&mut cs, &sample[at..end], w);
                at = end;
            }
            let fu: Counts = finish(&mut cu, w);
            let fs: Counts = finish(&mut cs, w);
            assert!(
                fu.words == ref_u.words
                    && fu.lines == ref_u.lines
                    && fu.chars == ref_u.chars
                    && fu.max_line == ref_u.max_line
            );
            assert!(
                fs.words == ref_s.words
                    && fs.lines == ref_s.lines
                    && fs.chars == ref_s.chars
                    && fs.max_line == ref_s.max_line
            );
        }
    }
}

#[test]
fn all_three_ascii_line_width_scanners_agree_with_step_on_bytes_0x00_0x7f() {
    let l_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let lwl: Wants = Wants {
        lines: true,
        words: true,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let all: Wants = all_wants();
    // Exercise every byte 0x00..=0x7f at every tab-stop column offset 0..=7 inside 128-byte blocks
    // (two full 64-byte SIMD iterations across scan_max_line_single x2, utf8_only, utf8_all).
    for col in 0..8 {
        let mut buf: Vec<u8> = vec![];
        for b in 0..128 {
            buf.push(b'\n');
            for _p in 0..col {
                buf.push(b'a')
            }
            buf.push(b as u8);
            buf.push(b'z');
            if (b & 7) == 0 {
                buf.push(b'\t')
            }
            buf.push(b'!');
        }
        // Pad to ensure both 64-byte SIMD blocks and tail run.
        for _k in 0..17 {
            buf.push(b'x')
        }
        let v: &[u8] = &buf;
        let rs_l: Counts = ref_counts(v, l_only, Encoding::Single);
        let rs_all: Counts = ref_counts(v, lwl, Encoding::Single);
        let ru_l: Counts = ref_counts(v, l_only, Encoding::Utf8);
        let ru_all: Counts = ref_counts(v, all, Encoding::Utf8);
        assert!(counts_bytes(v, l_only, Encoding::Single).max_line == rs_l.max_line);
        let gs: Counts = counts_bytes(v, lwl, Encoding::Single);
        assert!(
            gs.max_line == rs_all.max_line && gs.lines == rs_all.lines && gs.words == rs_all.words
        );
        assert!(counts_bytes(v, l_only, Encoding::Utf8).max_line == ru_l.max_line);
        let gu: Counts = counts_bytes(v, all, Encoding::Utf8);
        assert!(
            gu.max_line == ru_all.max_line
                && gu.lines == ru_all.lines
                && gu.words == ru_all.words
                && gu.chars == ru_all.chars
        );
        assert!(rs_l.max_line == ru_l.max_line);
    }
    // Check explicit control and boundary bytes (\t, \n, \x0b, \x0c, \r, 0x00, 0x1f, 0x20, 0x7e, 0x7f)
    // across exact 64-byte single-byte blocks with chunk splits and empty chunks.
    let mut edge: Vec<u8> = vec![];
    let specials: [u8; 10] = [
        0x00u8, b'\t', b'\n', 0x0bu8, 0x0cu8, b'\r', 0x1fu8, 0x20u8, 0x7eu8, 0x7fu8,
    ];
    for _rep in 0..12 {
        for si in 0..10 {
            edge.push(b'a');
            edge.push(specials[si]);
            edge.push(b'b');
        }
    }
    let ev: &[u8] = &edge;
    let er_s: Counts = ref_counts(ev, lwl, Encoding::Single);
    let er_u: Counts = ref_counts(ev, all, Encoding::Utf8);
    let splits: [usize; 9] = [1, 7, 8, 9, 31, 32, 63, 64, 65];
    for pi in 0..9 {
        let sz: usize = splits[pi];
        assert!(chunked_bytes(ev, sz, l_only, Encoding::Single).max_line == er_s.max_line);
        let gs: Counts = chunked_bytes(ev, sz, lwl, Encoding::Single);
        assert!(gs.max_line == er_s.max_line && gs.lines == er_s.lines && gs.words == er_s.words);
        assert!(chunked_bytes(ev, sz, l_only, Encoding::Utf8).max_line == er_u.max_line);
        let gu: Counts = chunked_bytes(ev, sz, all, Encoding::Utf8);
        assert!(
            gu.max_line == er_u.max_line
                && gu.lines == er_u.lines
                && gu.words == er_u.words
                && gu.chars == er_u.chars
        );
    }
    // Isolated per-byte 64-byte check so no byte's width can be masked by a longer sibling line.
    for col in 0..8 {
        for b in 0..128 {
            let mut one: [u8; 64] = [0u8; 64];
            for p in 0..col {
                one[p] = b'a'
            }
            one[col] = b as u8;
            one[col + 1] = b'z';
            let want_l: usize = ref_counts(&one[0..64], l_only, Encoding::Single).max_line;
            assert!(counts_bytes(&one[0..64], l_only, Encoding::Single).max_line == want_l);
            assert!(counts_bytes(&one[0..64], lwl, Encoding::Single).max_line == want_l);
            assert!(counts_bytes(&one[0..64], l_only, Encoding::Utf8).max_line == want_l);
            assert!(counts_bytes(&one[0..64], all, Encoding::Utf8).max_line == want_l);
        }
    }
    // Pure printable + line-end 64-byte blocks hit the `(width | ends) == u64.MAX` fast path.
    let fast_ends: [u8; 5] = [b'\n', 0x0cu8, b'\r', b' ', b'~'];
    for fi in 0..5 {
        for pos in 0..64 {
            let mut blk: [u8; 64] = [b'a'; 64];
            blk[pos] = fast_ends[fi];
            let want_l: usize = ref_counts(&blk[0..64], l_only, Encoding::Single).max_line;
            assert!(counts_bytes(&blk[0..64], l_only, Encoding::Single).max_line == want_l);
            assert!(counts_bytes(&blk[0..64], lwl, Encoding::Single).max_line == want_l);
            assert!(counts_bytes(&blk[0..64], l_only, Encoding::Utf8).max_line == want_l);
            assert!(counts_bytes(&blk[0..64], all, Encoding::Utf8).max_line == want_l);
        }
    }
    // Single-byte locale treats high bytes 0x80..=0xff as width 0 without ending a line.
    // Check each high byte in isolation across tab-stop columns 0..=7 with leading `'a'`s and
    // trailing `"zz"` inside a 64-byte block so a spurious `linepos` reset (e.g. on
    // 0x85/0x8a/0x8c/0x8d) cannot hide behind trailing bytes; also exercise the `tab != 0` path.
    for col in 0..8 {
        for b in 128..256 {
            let mut one: [u8; 64] = [0u8; 64];
            for p in 0..col {
                one[p] = b'a'
            }
            one[col] = b as u8;
            one[col + 1] = b'z';
            one[col + 2] = b'z';
            let want_s: Counts = ref_counts(&one[0..64], lwl, Encoding::Single);
            assert!(
                counts_bytes(&one[0..64], l_only, Encoding::Single).max_line == want_s.max_line
            );
            let gs: Counts = counts_bytes(&one[0..64], lwl, Encoding::Single);
            assert!(
                gs.max_line == want_s.max_line
                    && gs.lines == want_s.lines
                    && gs.words == want_s.words
            );
            one[col + 1] = b'\t';
            let want_t: Counts = ref_counts(&one[0..64], lwl, Encoding::Single);
            assert!(
                counts_bytes(&one[0..64], l_only, Encoding::Single).max_line == want_t.max_line
            );
            let gt: Counts = counts_bytes(&one[0..64], lwl, Encoding::Single);
            assert!(
                gt.max_line == want_t.max_line
                    && gt.lines == want_t.lines
                    && gt.words == want_t.words
            );
        }
    }
    // Combined high-byte buffer with leading and trailing `'a'`s (two 64-byte blocks + tail),
    // plus a `< 64` tail-only input with line-end lookalikes, 0xa0 (NBSP), and a tab.
    let mut hi: Vec<u8> = vec![];
    for _k in 0..10 {
        hi.push(b'a')
    }
    for b in 128..256 {
        hi.push(b as u8)
    }
    for _k in 0..10 {
        hi.push(b'a')
    }
    let hv: &[u8] = &hi;
    let hi_ref: Counts = ref_counts(hv, lwl, Encoding::Single);
    assert!(counts_bytes(hv, l_only, Encoding::Single).max_line == hi_ref.max_line);
    let hi_lwl: Counts = counts_bytes(hv, lwl, Encoding::Single);
    assert!(
        hi_lwl.max_line == hi_ref.max_line
            && hi_lwl.lines == hi_ref.lines
            && hi_lwl.words == hi_ref.words
    );
    let hi_tail: &[u8] = b"aaa\x80\x85\x8a\x8c\x8d\xa0\t\xfe\xffzz";
    let tail_ref: Counts = ref_counts(hi_tail, lwl, Encoding::Single);
    assert!(counts_bytes(hi_tail, l_only, Encoding::Single).max_line == tail_ref.max_line);
    let tail_lwl: Counts = counts_bytes(hi_tail, lwl, Encoding::Single);
    assert!(
        tail_lwl.max_line == tail_ref.max_line
            && tail_lwl.lines == tail_ref.lines
            && tail_lwl.words == tail_ref.words
    );
}

fn check_mask64(mask: usize, base: u32, target: usize) {
    for i in 0..64 {
        let bit: bool = ((mask >> i) & 1) != 0;
        let want: bool = char_width(base + (i as u32), Encoding::Utf8) == target;
        assert!(bit == want);
    }
}

#[test]
fn generated_width_bitmasks_match_char_width_for_every_covered_scalar() {
    check_mask64(width_mask(0x0900u32, 0), 0x0900u32, 0);
    check_mask64(width_mask(0x0940u32, 0), 0x0940u32, 0);
    for cp in 0x0900u32..0x0980u32 {
        assert!(char_width(cp, Encoding::Utf8) <= 1);
    }
    for i in 0..30 {
        let base: u32 = 0x0080u32 + ((i as u32) << 6u32);
        check_mask64(width_mask(base, 0), base, 0)
    }
    for cp in 0x0080u32..0x0800u32 {
        assert!(char_width(cp, Encoding::Utf8) <= 1);
    }
    for i in 0..4 {
        let base: u32 = 0x3000u32 + ((i as u32) << 6u32);
        check_mask64(width_mask(base, 2), base, 2);
        check_mask64(width_mask(base, 0), base, 0);
        assert!((width_mask(base, 2) & width_mask(base, 0)) == 0);
    }
    for i in 0..32 {
        let base: u32 = 0x1f300u32 + ((i as u32) << 6u32);
        check_mask64(width_mask(base, 2), base, 2)
    }
    for cp in 0x1f300u32..0x1fb00u32 {
        let w: usize = char_width(cp, Encoding::Utf8);
        assert!(w == 1 || w == 2);
    }
    for i in 0..7 {
        let base: u32 = 0x2600u32 + ((i as u32) << 6u32);
        check_mask64(width_mask(base, 2), base, 2)
    }
    for cp in 0x2600u32..0x27c0u32 {
        let w: usize = char_width(cp, Encoding::Utf8);
        assert!(w == 1 || w == 2);
    }
}

#[test]
fn width_width_rows_and_lookup_helpers_match_char_width_exhaustively() {
    assert!(width::WIDTH_ROWS.len() == 20544);
    for cp in 0x0080u32..0x0800u32 {
        let b0: u32 = 0xc0u32 | (cp >> 6u32);
        let b1: u32 = 0x80u32 | (cp & 0x3fu32);
        let w: u32 = b0 | (b1 << 8u32) | (0xbfu32 << 16u32);
        let enc: usize = width::columns(w) as usize;
        assert!(((enc & 1) + (enc >> 1)) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0x0800u32..0x10000u32 {
        if (0xd800u32..=0xdfffu32).contains(&cp) {
            continue;
        }
        let b0: u32 = 0xe0u32 | (cp >> 12u32);
        let b1: u32 = 0x80u32 | ((cp >> 6u32) & 0x3fu32);
        let b2: u32 = 0x80u32 | (cp & 0x3fu32);
        let w: u32 = b0 | (b1 << 8u32) | (b2 << 16u32);
        let enc: usize = width::columns(w) as usize;
        assert!(((enc & 1) + (enc >> 1)) == char_width(cp, Encoding::Utf8));
    }
    for cp in 0x1f000u32..0x20000u32 {
        let b2: usize = ((cp >> 6u32) & 0x3fu32) as usize;
        let b3: usize = (cp & 0x3fu32) as usize;
        let slot: usize = usize::from(width::WIDTH_ROWS[width::EMOJI + b2]);
        let enc: usize = usize::from(width::WIDTH_ROWS[(slot << 6) | b3]);
        assert!(((enc & 1) + (enc >> 1)) == char_width(cp, Encoding::Utf8));
    }
    let nonbmp: [u32; 6] = [
        0x10000u32,
        0x20000u32,
        0x30000u32,
        0xe0001u32,
        0xe0100u32,
        0x10ffffu32,
    ];
    for i in 0..nonbmp.len() {
        let cp: u32 = nonbmp[i];
        let b0: u32 = 0xf0u32 | (cp >> 18u32);
        let b1: u32 = 0x80u32 | ((cp >> 12u32) & 0x3fu32);
        let b2: u32 = 0x80u32 | ((cp >> 6u32) & 0x3fu32);
        let b3: u32 = 0x80u32 | (cp & 0x3fu32);
        let enc: usize =
            width::columns_beyond(b0 | (b1 << 8u32) | (b2 << 16u32) | (b3 << 24u32)) as usize;
        assert!(((enc & 1) + (enc >> 1)) == char_width(cp, Encoding::Utf8));
    }
    // Out-of-range codepoints (`>= U+110000`) and raw surrogate/all-ones bit patterns decode to 0.
    assert!(width::columns_beyond(0x808090f4u32) == 0);
    assert!(width::columns_beyond(0xffffffffu32) == 0);
    // `resolve_hard_max_line64` clears stale `w2` bits inside `hard`.
    let mut stale: Vec<u8> = vec![b'a'; 67];
    stale[0] = 0xc3u8;
    stale[1] = 0xa9u8;
    let mut sw1: usize = 0;
    let mut sw2: usize = 1;
    resolve_hard_max_line64(&stale, 0, 1, &mut sw1, &mut sw2);
    assert!(sw1 == 1 && sw2 == 0);
}

#[test]
fn wide_space_nibble32_and_pack_wide_space_64_match_all_19_sequences_and_carry_edges() {
    let (znb, ztr): (u32, u32) = wide_space_nibble32(b'a', b'b', b'c');
    assert!(znb == 0u32 && ztr == 0u32);
    let (nb_hit, nb_tr): (u32, u32) = wide_space_nibble32(0xc2u8, 0xa0u8, 0x00u8);
    assert!(nb_hit == 0xffffffffu32 && nb_tr == 0u32);
    let (nb_miss, _): (u32, u32) = wide_space_nibble32(0xc2u8, 0xa1u8, 0x80u8);
    assert!(nb_miss == 0u32);
    for b2 in 0u32..256u32 {
        let bv: u8 = b2 as u8;
        let (_, t80): (u32, u32) = wide_space_nibble32(0xe2u8, 0x80u8, bv);
        let want80: bool =
            (0x80u8..=0x8au8).contains(&bv) || bv == 0xa8u8 || bv == 0xa9u8 || bv == 0xafu8;
        assert!(t80 == (if want80 { 0xffffffffu32 } else { 0u32 }));
        let (_, t81): (u32, u32) = wide_space_nibble32(0xe2u8, 0x81u8, bv);
        let want81: bool = bv == 0x9fu8 || bv == 0xa0u8;
        assert!(t81 == (if want81 { 0xffffffffu32 } else { 0u32 }));
    }
    let (_, te1): (u32, u32) = wide_space_nibble32(0xe1u8, 0x9au8, 0x80u8);
    let (_, te3): (u32, u32) = wide_space_nibble32(0xe3u8, 0x80u8, 0x80u8);
    assert!(te1 == 0xffffffffu32 && te3 == 0xffffffffu32);
    let (w0, c0): (usize, usize) = pack_wide_space_64(0u32, 0u32, 0u32, 0u32);
    assert!(w0 == 0 && c0 == 0);
    let (w1, c1): (usize, usize) = pack_wide_space_64(1u32, 0u32, 0x80000000u32, 0u32);
    assert!(w1 == (3 | (1 << 63)) && c1 == 1);
    let (w2, c2): (usize, usize) = pack_wide_space_64(0u32, 0u32, 0u32, 0x40000000u32);
    assert!(w2 == (3 << 62) && c2 == 1);
    let (w3, c3): (usize, usize) = pack_wide_space_64(0u32, 0u32, 0u32, 0x80000000u32);
    assert!(w3 == (1 << 63) && c3 == 3);
}

#[test]
fn new_utf_8_scan_helpers_handle_degenerate_bounds_and_chunk_split_6_byte_sequences() {
    let empty: &[u8] = b"";
    let short: &[u8] = b"ab";
    let mut w: usize = 7;
    let mut l: usize = 3;
    let mut pw: usize = 5;
    assert!(scan_words_utf8_wide(empty, 0, 0, true, &mut w, &mut l, &mut pw) == 0);
    assert!(scan_words_utf8_wide(short, 0, 2, false, &mut w, &mut l, &mut pw) == 0);
    assert!(scan_words_utf8_wide(b"1234567890", 5, 4, true, &mut w, &mut l, &mut pw) == 5);
    let buf70: Vec<u8> = vec![b'a'; 70];
    assert!(scan_words_utf8_wide(&buf70, 0, 69, false, &mut w, &mut l, &mut pw) == 0);
    assert!(scan_words_utf8_wide(&buf70, 5, 68, false, &mut w, &mut l, &mut pw) == 5);
    assert!(scan_words_utf8_wide(&buf70, 100, 100, false, &mut w, &mut l, &mut pw) == 100);
    assert!(w == 7 && l == 3 && pw == 5);

    let mut lp: usize = 2;
    let mut ml: usize = 9;
    assert!(scan_max_line_utf8_valid_span(empty, 0, 0, &mut lp, &mut ml) == 0);
    assert!(scan_max_line_utf8_valid_span(&buf70, 10, 5, &mut lp, &mut ml) == 10);
    assert!(scan_max_line_utf8_valid_span(&buf70, 4, 70, &mut lp, &mut ml) == 4);
    assert!(scan_max_line_utf8_valid_span(&buf70, 0, 1000, &mut lp, &mut ml) == 0);
    assert!(
        scan_max_line_utf8_valid_span(&buf70, usize::MAX, usize::MAX, &mut lp, &mut ml)
            == usize::MAX
    );
    let mut c_na: Counts = Counts::new(Encoding::Utf8);
    let mut cap: usize = 0;
    let mut bad: usize = usize::MAX;
    assert!(
        scan_max_line_utf8_nonascii(empty, 0, &mut c_na, &mut lp, &mut ml, &mut cap, &mut bad) == 0
    );
    assert!(
        scan_max_line_utf8_nonascii(&buf70, 0, &mut c_na, &mut lp, &mut ml, &mut cap, &mut bad)
            == 0
    );
    assert!(lp == 2 && ml == 9);
    let mut rw1: usize = 0x55;
    let mut rw2: usize = 0xaa;
    resolve_hard_max_line64(empty, 0, 1, &mut rw1, &mut rw2);
    resolve_hard_max_line64(&buf70, 0, 0, &mut rw1, &mut rw2);
    resolve_hard_max_line64(&buf70, 4, 1, &mut rw1, &mut rw2);
    resolve_hard_max_line64(&buf70, 100, 1, &mut rw1, &mut rw2);
    assert!(rw1 == 0x55 && rw2 == 0xaa);

    let mut c_empty: Counts = Counts::new(Encoding::Utf8);
    scan_words_chars_utf8(&mut c_empty, empty, true);
    assert!(c_empty.words == 0 && c_empty.chars == 0 && c_empty.lines == 0);
    let mut c_asc: Counts = Counts::new(Encoding::Utf8);
    scan_max_line_utf8_all(&mut c_asc, b"hello world\n", all_wants());
    let _ = finish(&mut c_asc, all_wants());
    assert!(c_asc.lines == 1 && c_asc.words == 2 && c_asc.chars == 12 && c_asc.max_line == 11);

    // 6-byte Linux sequence placed at offset 63..69 of a 69-byte first chunk (`n - 6 == 63`),
    // plus a mid-sequence split at offset 66 below.
    let mut split: Vec<u8> = vec![b'a'; 63];
    split.push(0xfcu8);
    split.push(0x84u8);
    split.push(0x80u8);
    split.push(0x80u8);
    split.push(0x80u8);
    split.push(0x80u8);
    split.push(b' ');
    split.push(b'b');
    split.push(10u8);
    let sv: &[u8] = &split;
    let wm: Wants = Wants {
        lines: true,
        words: true,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let want: Counts = ref_counts(sv, all_wants(), Encoding::Utf8);
    let mut c_wm: Counts = Counts::new(Encoding::Utf8);
    scan_words_chars_utf8(&mut c_wm, &sv[0..69], true);
    scan_words_chars_utf8(&mut c_wm, &sv[69..sv.len()], true);
    let _ = finish(&mut c_wm, wm);
    assert!(c_wm.lines == want.lines && c_wm.words == want.words && c_wm.chars == want.chars);
    let mut c_all: Counts = Counts::new(Encoding::Utf8);
    scan_max_line_utf8_all(&mut c_all, &sv[0..69], all_wants());
    scan_max_line_utf8_all(&mut c_all, &sv[69..sv.len()], all_wants());
    let _ = finish(&mut c_all, all_wants());
    assert!(
        c_all.lines == want.lines
            && c_all.words == want.words
            && c_all.chars == want.chars
            && c_all.max_line == want.max_line
    );
    let mut c_mid: Counts = Counts::new(Encoding::Utf8);
    scan_max_line_utf8_all(&mut c_mid, &sv[0..66], all_wants());
    scan_max_line_utf8_all(&mut c_mid, &sv[66..sv.len()], all_wants());
    let _ = finish(&mut c_mid, all_wants());
    assert!(
        c_mid.lines == want.lines
            && c_mid.words == want.words
            && c_mid.chars == want.chars
            && c_mid.max_line == want.max_line
    );
}

#[test]
fn scan_max_line_utf8_nonascii_masks_unaligned_span_cap_and_handles_backoff() {
    let w: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    // 200 bytes of 'A' with U+00E9 (C3 A9) at 3..5 and invalid lead 0xF0 at 130.
    // Expected display width: 3 + 1 + 125 + 0 + 69 = 198.
    let mut buf: Vec<u8> = vec![b'A'; 200];
    buf[3] = 0xc3u8;
    buf[4] = 0xa9u8;
    buf[130] = 0xf0u8;
    let sv: &[u8] = &buf;
    let want: Counts = ref_counts(sv, w, Encoding::Utf8);
    assert!(want.max_line == 198);
    let caps: [usize; 3] = [131, 159, 160];
    for ci in 0..caps.len() {
        let mut c1: Counts = Counts::new(Encoding::Utf8);
        let mut lp1: usize = 3;
        let mut ml1: usize = 0;
        let mut cap1: usize = caps[ci];
        let mut bad1: usize = 0;
        let at1: usize =
            scan_max_line_utf8_nonascii(sv, 3, &mut c1, &mut lp1, &mut ml1, &mut cap1, &mut bad1);
        assert!((cap1 & 31) == 0);
        c1.linepos = lp1;
        c1.max_line = ml1;
        for i in at1..sv.len() {
            step(&mut c1, sv[i], w)
        }
        assert!(c1.linepos == 198 && finish(&mut c1, w).max_line == want.max_line);
        let mut c2: Counts = Counts::new(Encoding::Utf8);
        let mut lp2: usize = 3;
        let mut ml2: usize = 0;
        let mut cap2: usize = caps[ci];
        let mut bad2: usize = 0;
        let at2: usize =
            scan_max_line_utf8_nonascii(sv, 3, &mut c2, &mut lp2, &mut ml2, &mut cap2, &mut bad2);
        assert!((cap2 & 31) == 0);
        c2.linepos = lp2;
        c2.max_line = ml2;
        for i in at2..sv.len() {
            step(&mut c2, sv[i], w)
        }
        assert!(c2.linepos == 198 && finish(&mut c2, w).max_line == want.max_line);
    }
    // `start > n` returns `start` without modifying state.
    let mut c_oob: Counts = Counts::new(Encoding::Utf8);
    let mut lp_o: usize = 5;
    let mut ml_o: usize = 9;
    let mut cap_o: usize = 131;
    let mut bad_o: usize = 1;
    assert!(
        scan_max_line_utf8_nonascii(
            sv, 250, &mut c_oob, &mut lp_o, &mut ml_o, &mut cap_o, &mut bad_o
        ) == 250
    );
    assert!(lp_o == 5 && ml_o == 9 && cap_o == 131 && bad_o == 1);
    // Invalid run saturates `bad_streak` to 2, then a valid UTF-8 span recovers `bad_streak` to 0.
    let inv: Vec<u8> = vec![0xffu8; 1400];
    let iv: &[u8] = &inv;
    let mut c_inv: Counts = Counts::new(Encoding::Utf8);
    let mut lp_i: usize = 0;
    let mut ml_i: usize = 0;
    let mut cap_i: usize = UTF8_SPAN_MAX;
    let mut bad_i: usize = 0;
    let at_i: usize = scan_max_line_utf8_nonascii(
        iv, 0, &mut c_inv, &mut lp_i, &mut ml_i, &mut cap_i, &mut bad_i,
    );
    assert!(at_i > 0 && bad_i == 2 && cap_i == 128);
    let mut val: Vec<u8> = vec![];
    for _i in 0..160 {
        val.push(0xc3u8);
        val.push(0xa9u8);
    }
    let vv: &[u8] = &val;
    let mut c_val: Counts = Counts::new(Encoding::Utf8);
    let mut lp_v: usize = 2;
    let mut ml_v: usize = 0;
    let mut cap_v: usize = 128;
    let mut bad_v: usize = 2;
    let at_v: usize = scan_max_line_utf8_nonascii(
        vv, 4, &mut c_val, &mut lp_v, &mut ml_v, &mut cap_v, &mut bad_v,
    );
    assert!(at_v > 4 && bad_v == 0 && cap_v > 128);
    c_val.linepos = lp_v;
    c_val.max_line = ml_v;
    for i in at_v..vv.len() {
        step(&mut c_val, vv[i], w)
    }
    assert!(finish(&mut c_val, w).max_line == 160);
}

#[test]
fn scan_words_utf8_wide_saturates_caller_counters_instead_of_wrapping() {
    let mut one: Vec<u8> = vec![0x20u8; 66];
    one[0] = 0xffu8;
    one[1] = 0x0au8;
    let sv1: &[u8] = &one;

    // Exact overflow reproducer: u64.MAX + 1 saturates for both words and lines.
    let mut w_max: usize = usize::MAX;
    let mut l_max: usize = usize::MAX;
    let mut pw: usize = 0;
    assert!(scan_words_utf8_wide(sv1, 0, 64, true, &mut w_max, &mut l_max, &mut pw) == 64);
    assert!(w_max == usize::MAX && l_max == usize::MAX && pw == 0);

    let mut wc_max: usize = usize::MAX;
    let mut lc_max: usize = usize::MAX;
    let mut pwc: usize = 0;
    assert!(scan_words_utf8_wide(sv1, 0, 64, true, &mut wc_max, &mut lc_max, &mut pwc) == 64);
    assert!(wc_max == usize::MAX && lc_max == usize::MAX && pwc == 0);

    // want_lines == false saturates words and leaves lines untouched.
    let mut w_nl: usize = usize::MAX;
    let mut l_nl: usize = 42;
    let mut pw_nl: usize = 0;
    assert!(scan_words_utf8_wide(sv1, 0, 64, false, &mut w_nl, &mut l_nl, &mut pw_nl) == 64);
    assert!(w_nl == usize::MAX && l_nl == 42 && pw_nl == 0);

    // u64.MAX - 1 + 2 saturates to u64.MAX (2 words, 2 lines).
    let mut two: Vec<u8> = vec![0x20u8; 66];
    two[0] = 0xffu8;
    two[1] = 0x0au8;
    two[2] = 0xffu8;
    two[3] = 0x0au8;
    let sv2: &[u8] = &two;
    let mut w_near: usize = usize::MAX - 1;
    let mut l_near: usize = usize::MAX - 1;
    let mut pw_near: usize = 0;
    assert!(scan_words_utf8_wide(sv2, 0, 64, true, &mut w_near, &mut l_near, &mut pw_near) == 64);
    assert!(w_near == usize::MAX && l_near == usize::MAX && pw_near == 0);

    // Normal starting value increments accurately.
    let mut w_ok: usize = 10;
    let mut l_ok: usize = 10;
    let mut pw_ok: usize = 0;
    assert!(scan_words_utf8_wide(sv1, 0, 64, true, &mut w_ok, &mut l_ok, &mut pw_ok) == 64);
    assert!(w_ok == 11 && l_ok == 11 && pw_ok == 0);

    let mut w_ok2: usize = 10;
    let mut l_ok2: usize = 10;
    let mut pw_ok2: usize = 0;
    assert!(scan_words_utf8_wide(sv2, 0, 64, true, &mut w_ok2, &mut l_ok2, &mut pw_ok2) == 64);
    assert!(w_ok2 == 12 && l_ok2 == 12 && pw_ok2 == 0);
}

#[test]
fn count_utf8_chars_simd_matches_ref_counts_across_all_b0_b1_pairs_and_chunk_boundaries() {
    // Exhaustive sweep of all 256 x 256 (b0, b1) pairs with valid 4-byte continuation tails
    // (covers 1..6-byte leads, C0/C1 vs D0/D1, E0/ED, F0/F4..F7, F8..FD, and FE/FF).
    let mut pair_cont: Vec<u8> = vec![];
    let mut pair_ascii: Vec<u8> = vec![];
    for b0 in 0..256 {
        for b1 in 0..256 {
            pair_cont.push(b0 as u8);
            pair_cont.push(b1 as u8);
            pair_cont.push(0x80u8);
            pair_cont.push(0x80u8);
            pair_cont.push(0x80u8);
            pair_cont.push(0x80u8);
            pair_cont.push(0x41u8);
            pair_ascii.push(b0 as u8);
            pair_ascii.push(b1 as u8);
            pair_ascii.push(0x41u8);
            pair_ascii.push(0x80u8);
        }
    }
    for _i in 0..16 {
        pair_cont.push(0x41u8);
        pair_ascii.push(0x41u8);
    }
    let m_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let pc_v: &[u8] = &pair_cont;
    let pa_v: &[u8] = &pair_ascii;
    assert!(
        counts_bytes(pc_v, m_only, Encoding::Utf8).chars
            == ref_counts(pc_v, m_only, Encoding::Utf8).chars
    );
    assert!(
        counts_bytes(pa_v, m_only, Encoding::Utf8).chars
            == ref_counts(pa_v, m_only, Encoding::Utf8).chars
    );

    // Lane-saturation boundary at UTF8_COUNT_CHUNK (8128): all-invalid bytes push every lane of
    // `inv` to 254 (<= 255) without wrapping, and alternating ASCII/invalid counts exactly.
    let all_inv: Vec<u8> = vec![0xffu8; UTF8_COUNT_CHUNK + 128];
    let (ai_at, ai_ch): (usize, usize) = count_utf8_chars_simd(&all_inv, 0, all_inv.len());
    assert!(ai_at == UTF8_COUNT_CHUNK + 64 && ai_ch == 0);
    let mut alt: Vec<u8> = vec![];
    for i in 0..UTF8_COUNT_CHUNK + 128 {
        alt.push(if (i & 1) == 0 { 0x61u8 } else { 0xffu8 });
    }
    let alt_v: &[u8] = &alt;
    let (al_at, al_ch): (usize, usize) = count_utf8_chars_simd(alt_v, 0, usize::MAX);
    assert!(al_at == UTF8_COUNT_CHUNK + 64 && al_ch == (UTF8_COUNT_CHUNK + 64) / 2);

    // Direct 6-byte extended UTF-8 (FC 84 80 80 80 80) straddling offset 63 skips all 5 trailing
    // continuations when exiting `count_utf8_chars_simd` and matches Linux glibc vs RFC rules.
    let mut ext: Vec<u8> = vec![0x61u8; 128];
    ext[63] = 0xfcu8;
    ext[64] = 0x84u8;
    ext[65] = 0x80u8;
    ext[66] = 0x80u8;
    ext[67] = 0x80u8;
    ext[68] = 0x80u8;
    let (ex_at, ex_ch): (usize, usize) = count_utf8_chars_simd(&ext, 0, 64);
    assert!(ex_at == 69);
    assert!(ex_ch == (if cfg!(target_os = "linux") { 64 } else { 63 }));
}

#[test]
fn scan_chars_only_saturates_u64_max_counters_and_drains_pending_multi_byte_state() {
    let lm: Wants = Wants {
        lines: true,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };
    let m_only: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: false,
    };

    // Non-ASCII payload with aborted pending 3-byte lead followed by valid 2-byte 'é' and newline.
    let mut payload: Vec<u8> = vec![0x61u8; 128];
    payload[0] = 0xc3u8;
    payload[1] = 0xa9u8;
    payload[2] = 10u8;
    payload[3] = 0xffu8;
    let pv: &[u8] = &payload;

    // Positive control: pending sequence aborted at index 0 does not swallow 'é'.
    let mut c_ok: Counts = Counts::new(Encoding::Utf8);
    c_ok.chars = 10;
    c_ok.lines = 10;
    c_ok.need = 2u8;
    c_ok.lo = 0xa0u8;
    c_ok.hi = 0xbfu8;
    scan_chars_only(&mut c_ok, pv, lm);
    assert!(c_ok.need == 0u8 && c_ok.chars == 136 && c_ok.lines == 11);

    // Saturation at u64.MAX on both pending-drain + non-ASCII and pure-ASCII paths.
    let mut c_max: Counts = Counts::new(Encoding::Utf8);
    c_max.chars = usize::MAX;
    c_max.lines = usize::MAX;
    c_max.need = 1u8;
    let mut cont_buf: Vec<u8> = vec![0x61u8; 128];
    cont_buf[0] = 0x80u8;
    cont_buf[1] = 10u8;
    scan_chars_only(&mut c_max, &cont_buf, lm);
    assert!(c_max.need == 0u8 && c_max.chars == usize::MAX && c_max.lines == usize::MAX);

    let mut c_near: Counts = Counts::new(Encoding::Utf8);
    c_near.chars = usize::MAX - 1;
    scan_chars_only(&mut c_near, b"abc", m_only);
    assert!(c_near.chars == usize::MAX);

    // Partial continuation-only 1-byte chunk preserves remaining `c.need`.
    let mut c_part: Counts = Counts::new(Encoding::Utf8);
    c_part.need = 3u8;
    let one_cont: Vec<u8> = vec![0x80u8];
    scan_chars_only(&mut c_part, &one_cont, m_only);
    assert!(c_part.need == 2u8 && c_part.chars == 0);
}

#[test]
fn resolve_hard_max_line64_matches_fast_utf8_width_across_all_2_3_and_f0_9f_sequences() {
    let mut buf: [u8; 67] = [0x20u8; 67];
    let mut pack: usize = 0;
    let mut hard: usize = 0;
    let mut want1: usize = 0;
    let mut want2: usize = 0;
    // Helper closure-free flush via loop: verify every packed batch of 16 4-byte-spaced leads.
    for b0 in 0xc2..0xe0 {
        for b1 in 0x80..0xc0 {
            let p: usize = pack << 2;
            let b2: u8 = ((b0 + b1) & 0xff) as u8;
            buf[p] = b0 as u8;
            buf[p + 1] = b1 as u8;
            buf[p + 2] = b2;
            buf[p + 3] = 0x20u8;
            let cp: u32 = (((b0 & 0x1f) << 6) | (b1 & 0x3f)) as u32;
            let cw: usize = fast_utf8_width(cp);
            hard |= 1 << p;
            if cw >= 1 {
                want1 |= 1 << p
            }
            if cw == 2 {
                want2 |= 1 << p
            }
            pack += 1;
            if pack == 16 {
                let mut w1: usize = 0xaaaa_aaaa_aaaa_aaaa | hard;
                let mut w2: usize = 0x2222_2222_2222_2222;
                resolve_hard_max_line64(&buf[0..67], 0, hard, &mut w1, &mut w2);
                assert!(w1 == (0xaaaa_aaaa_aaaa_aaaa | want1));
                assert!(w2 == (0x2222_2222_2222_2222 | want2));
                pack = 0;
                hard = 0;
                want1 = 0;
                want2 = 0;
            }
        }
    }
    assert!(pack == 0);

    for b0 in 0xe0..0xf0 {
        for b1 in 0x80..0xc0 {
            if (b0 == 0xe0 && b1 < 0xa0) || (b0 == 0xed && b1 >= 0xa0) {
                continue;
            }
            for b2 in 0x80..0xc0 {
                let p: usize = pack << 2;
                buf[p] = b0 as u8;
                buf[p + 1] = b1 as u8;
                buf[p + 2] = b2 as u8;
                buf[p + 3] = 0x20u8;
                let cp: u32 = (((b0 & 0x0f) << 12) | ((b1 & 0x3f) << 6) | (b2 & 0x3f)) as u32;
                let cw: usize = fast_utf8_width(cp);
                hard |= 1 << p;
                if cw >= 1 {
                    want1 |= 1 << p
                }
                if cw == 2 {
                    want2 |= 1 << p
                }
                pack += 1;
                if pack == 16 {
                    let mut w1: usize = hard;
                    let mut w2: usize = 0;
                    resolve_hard_max_line64(&buf[0..67], 0, hard, &mut w1, &mut w2);
                    assert!(w1 == want1 && w2 == want2);
                    pack = 0;
                    hard = 0;
                    want1 = 0;
                    want2 = 0;
                }
            }
        }
    }
    assert!(pack == 0);

    for b2 in 0x80..0xc0 {
        for b3 in 0x80..0xc0 {
            let p: usize = pack << 2;
            buf[p] = 0xf0u8;
            buf[p + 1] = 0x9fu8;
            buf[p + 2] = b2 as u8;
            buf[p + 3] = b3 as u8;
            let cp: u32 = 0x1f000u32 + (((b2 & 0x3f) << 6) | (b3 & 0x3f)) as u32;
            let cw: usize = fast_utf8_width(cp);
            hard |= 1 << p;
            if cw >= 1 {
                want1 |= 1 << p
            }
            if cw == 2 {
                want2 |= 1 << p
            }
            pack += 1;
            if pack == 16 {
                let mut w1: usize = hard;
                let mut w2: usize = 0;
                resolve_hard_max_line64(&buf[0..67], 0, hard, &mut w1, &mut w2);
                assert!(w1 == want1 && w2 == want2);
                pack = 0;
                hard = 0;
                want1 = 0;
                want2 = 0;
            }
        }
    }
    assert!(pack == 0);

    // Single-bit fast path (bit 0 and bit 63), non-F09F 4-byte planes, and stale w1 clearing.
    let samples: [[u8; 4]; 6] = [
        [0xe2u8, 0x80, 0x8b, 0x20],
        [0xe0u8, 0xa5, 0x81, 0x20],
        [0xc2u8, 0xa0, 0x20, 0x20],
        [0xf0u8, 0x9f, 0x98, 0x80],
        [0xf0u8, 0xa0, 0x80, 0x80],
        [0xf4u8, 0x8f, 0xbf, 0xbf],
    ];
    let sample_w: [usize; 6] = [0, 0, 1, 2, 2, 1];
    let positions: [usize; 3] = [0, 31, 63];
    for si in 0..6 {
        for pi in 0..3 {
            let p: usize = positions[pi];
            let mut sbuf: [u8; 67] = [0x20u8; 67];
            sbuf[p] = samples[si][0];
            sbuf[p + 1] = samples[si][1];
            sbuf[p + 2] = samples[si][2];
            sbuf[p + 3] = samples[si][3];
            let bit: usize = 1 << p;
            let keep: usize = 1 << 17;
            let mut w1: usize = bit | keep;
            let mut w2: usize = keep;
            resolve_hard_max_line64(&sbuf[0..67], 0, bit, &mut w1, &mut w2);
            assert!(w1 == (keep | (if sample_w[si] >= 1 { bit } else { 0 })));
            assert!(w2 == (keep | (if sample_w[si] == 2 { bit } else { 0 })));
        }
    }
    // Verify short-slice / hard==0 guards leave outputs untouched.
    let mut g1: usize = 0x1234;
    let mut g2: usize = 0x5678;
    resolve_hard_max_line64(&buf[0..66], 0, 1, &mut g1, &mut g2);
    resolve_hard_max_line64(&buf[0..67], 1, 1, &mut g1, &mut g2);
    resolve_hard_max_line64(&buf[0..67], 0, 0, &mut g1, &mut g2);
    assert!(g1 == 0x1234 && g2 == 0x5678);
}

fn ref_advance_tabs_ascii(
    max_line: usize,
    linepos: usize,
    ends: usize,
    tab: usize,
) -> (usize, usize) {
    let mut best: usize = max_line;
    let mut pos: usize = linepos;
    for i in 0..64 {
        let bit: usize = 1 << i;
        if (ends & bit) != 0 {
            if pos > best {
                best = pos
            }
            pos = 0;
        } else if (tab & bit) != 0 {
            let step_col: usize = 8 - (pos & 7);
            pos = if usize::MAX - pos < step_col {
                usize::MAX
            } else {
                pos + step_col
            };
        } else if pos < usize::MAX {
            pos += 1;
        }
    }
    (pos, best)
}

#[test]
fn advance_tabs_ascii_matches_scalar_reference_across_gaps_edges_and_saturation() {
    let tab_masks: [usize; 10] = [
        0,
        1,
        1 << 63,
        1 | (1 << 1),
        1 | (1 << 7) | (1 << 8) | (1 << 16),
        1 | (1 << 9) | (1 << 25) | (1 << 41),
        1 | (1 << 17) | (1 << 50) | (1 << 63),
        0x5555_5555_5555_5555,
        0x0101_0101_0101_0101,
        usize::MAX,
    ];
    let end_masks: [usize; 7] = [
        0,
        1,
        1 << 63,
        (1 << 10) | (1 << 32) | (1 << 63),
        0x0001_0001_0001_0001,
        0x8000_0000_0000_0001,
        usize::MAX,
    ];
    let starts: [usize; 10] = [
        0,
        1,
        6,
        7,
        8,
        15,
        usize::MAX - 20,
        usize::MAX - 15,
        usize::MAX - 7,
        usize::MAX,
    ];
    for ti in 0..10 {
        for ei in 0..7 {
            let ends: usize = end_masks[ei];
            let tab: usize = tab_masks[ti] & !ends;
            for si in 0..10 {
                let got: (usize, usize) = advance_tabs_ascii(12, starts[si], ends, tab);
                let want: (usize, usize) = ref_advance_tabs_ascii(12, starts[si], ends, tab);
                assert!(got.0 == want.0 && got.1 == want.1);
            }
        }
    }
}

#[test]
fn scan_max_line_utf8_all_fused_ml_matches_ref_counts_across_splits_and_invalid_utf_8() {
    let w_ml: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: true,
    };
    let w_all: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: true,
        max_line: true,
    };
    // Build payload exercising: valid multi-script, early all-ASCII break (>128 B), tabs,
    // invalid/overlong/surrogate bytes, Linux 5/6-byte sequences, and 6+ trailing continuations.
    let mut v: Vec<u8> = vec![];
    let unit_str: &str = "a\u{00e9}\u{00a0}\u{05e9}\u{0645}\u{0928}\u{0941}\u{200b}\u{2014}\u{3042}\u{3093}\u{4e2d}\u{d55c}\u{ff01}\u{fe0f}\u{1f600}\u{1f680}\t\n";
    let unit: Vec<u8> = unit_str.as_bytes().to_vec();
    let uv: &[u8] = &unit;
    for _r in 0..40 {
        for i in 0..uv.len() {
            v.push(uv[i])
        }
    }
    for _r in 0..320 {
        v.push(b'x')
    }
    v.push(b'\n');
    let bad: [u8; 24] = [
        0xc0u8, 0x80, 0xed, 0xa0, 0x80, 0xf0, 0x80, 0x80, 0x80, 0xf4, 0x90, 0x80, 0x80, 0xfc, 0x84,
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x0a,
    ];
    for _r in 0..12 {
        for i in 0..24 {
            v.push(bad[i])
        }
        for _k in 0..64 {
            v.push(b'y')
        }
        v.push(b'\t');
        v.push(b'\n');
    }
    let data: &[u8] = &v;
    let want_ml: Counts = ref_counts(data, w_ml, Encoding::Utf8);
    let want_all: Counts = ref_counts(data, w_all, Encoding::Utf8);
    let splits: [usize; 10] = [1, 2, 3, 63, 64, 65, 67, 96, 128, 512];
    for si in 0..10 {
        let sp: usize = splits[si];
        let mut c1: Counts = Counts::new(Encoding::Utf8);
        let mut c2: Counts = Counts::new(Encoding::Utf8);
        let mut at: usize = 0;
        while at < data.len() {
            let next: usize = if data.len() - at > sp {
                at + sp
            } else {
                data.len()
            };
            scan_max_line_utf8_all(&mut c1, &data[at..next], w_ml);
            scan_max_line_utf8_all(&mut c2, &data[at..next], w_all);
            at = next;
        }
        let f1: Counts = finish(&mut c1, w_ml);
        let f2: Counts = finish(&mut c2, w_all);
        assert!(f1.chars == want_ml.chars && f1.max_line == want_ml.max_line);
        assert!(f2.lines == want_all.lines && f2.words == want_all.words);
        assert!(f2.chars == want_all.chars && f2.max_line == want_all.max_line);
    }
    // Saturation check near u64::MAX.
    let mut cs: Counts = Counts::new(Encoding::Utf8);
    cs.chars = usize::MAX - 2;
    scan_max_line_utf8_all(&mut cs, data, w_ml);
    assert!(cs.chars == usize::MAX);
}

#[test]
fn valid_until_cache_reuse_across_sparse_utf_8_and_trailing_invalid_bytes() {
    let w_l: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let w_ml: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: true,
    };
    let w_all: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: true,
        max_line: true,
    };
    let mut v: Vec<u8> = vec![];
    let motif: &str = "plain ascii run with \ttabs\tand length to clear sixty-four byte blocks easily caf\u{00e9} \u{4e2d}\u{3042}\u{1f680}\n";
    let mv: Vec<u8> = motif.as_bytes().to_vec();
    let mb: &[u8] = &mv;
    // Exceed UTF8_SPAN_MAX (16320) so valid_until is reused across multiple ASCII gaps and refilled.
    for _r in 0..160 {
        for i in 0..mb.len() {
            v.push(mb[i])
        }
    }
    // Invalid bytes placed directly after the valid span boundary plus 2/3/4-byte valid tails.
    let tail: [u8; 20] = [
        0xc3u8, 0xa9, 0xe4, 0xb8, 0xad, 0xc0, 0x80, 0xed, 0xa0, 0x80, 0x80, 0xf4, 0x90, 0x80, 0x80,
        0x09, 0x0b, 0x0c, 0x0d, 0x0a,
    ];
    for _r in 0..8 {
        for i in 0..20 {
            v.push(tail[i])
        }
        for _k in 0..128 {
            v.push(b'z')
        }
        v.push(b'\n');
    }
    let data: &[u8] = &v;
    let want_l: Counts = ref_counts(data, w_l, Encoding::Utf8);
    let want_ml: Counts = ref_counts(data, w_ml, Encoding::Utf8);
    let want_all: Counts = ref_counts(data, w_all, Encoding::Utf8);
    let splits: [usize; 9] = [63, 64, 65, 96, 128, 1024, 16319, 16320, 32768];
    for si in 0..9 {
        let sp: usize = splits[si];
        let mut cl: Counts = Counts::new(Encoding::Utf8);
        let mut cml: Counts = Counts::new(Encoding::Utf8);
        let mut call: Counts = Counts::new(Encoding::Utf8);
        let mut at: usize = 0;
        while at < data.len() {
            let next: usize = if data.len() - at > sp {
                at + sp
            } else {
                data.len()
            };
            scan(&mut cl, &data[at..next], w_l);
            scan(&mut cml, &data[at..next], w_ml);
            scan(&mut call, &data[at..next], w_all);
            at = next;
        }
        let fl: Counts = finish(&mut cl, w_l);
        let fml: Counts = finish(&mut cml, w_ml);
        let fall: Counts = finish(&mut call, w_all);
        assert!(fl.max_line == want_l.max_line);
        assert!(fml.max_line == want_ml.max_line && fml.chars == want_ml.chars);
        assert!(fall.lines == want_all.lines && fall.words == want_all.words);
        assert!(fall.chars == want_all.chars && fall.max_line == want_all.max_line);
    }
}

#[test]
fn has_ws_lead_64_skips_non_ws_high_bytes_and_splits_adjacent_unicode_spaces() {
    let w_lwc: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: false,
        max_line: false,
    };
    let w_w: Wants = Wants {
        lines: false,
        words: true,
        bytes: false,
        chars: false,
        max_line: false,
    };
    // Non-whitespace high bytes (including lead-byte collisions C2 A1, E2 80 8B, E2 80 94, E3 80 81)
    // mixed with all 19 non-ASCII Unicode white-space code points shifted across 64-byte boundaries.
    let mut v: Vec<u8> = vec![];
    let body: &str = "caf\u{00e9}\u{00a1}\u{0153}\u{041f}\u{0928}\u{200b}\u{2014}\u{3001}\u{205e}\u{2061}\u{4e2d}\u{1f680}a\u{00a0}b\u{1680}c\u{2000}d\u{2001}e\u{2002}f\u{2003}g\u{2004}h\u{2005}i\u{2006}j\u{2007}k\u{2008}l\u{2009}m\u{200a}n\u{2028}o\u{2029}p\u{202f}q\u{205f}r\u{2060}s\u{3000}t\n";
    let bv: Vec<u8> = body.as_bytes().to_vec();
    let bb: &[u8] = &bv;
    for pad in 0..8 {
        for _p in 0..pad {
            v.push(b'x')
        }
        for _r in 0..4 {
            for i in 0..bb.len() {
                v.push(bb[i])
            }
        }
    }
    let data: &[u8] = &v;
    let want: Counts = ref_counts(data, w_lwc, Encoding::Utf8);
    let mut c1: Counts = Counts::new(Encoding::Utf8);
    let mut c2: Counts = Counts::new(Encoding::Utf8);
    scan(&mut c1, data, w_lwc);
    scan(&mut c2, data, w_w);
    let f1: Counts = finish(&mut c1, w_lwc);
    let f2: Counts = finish(&mut c2, w_w);
    assert!(f1.lines == want.lines && f1.words == want.words && f2.words == want.words);
}

#[test]
fn sticky_tab_run_transitions_and_saturation_near_u64_max() {
    let w_l: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: false,
        max_line: true,
    };
    let w_lwcl: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: false,
        max_line: true,
    };
    let w_ml: Wants = Wants {
        lines: false,
        words: false,
        bytes: false,
        chars: true,
        max_line: true,
    };
    let mut v: Vec<u8> = vec![];
    // Tab run -> 15 clean blocks (stays sticky) -> tab -> 17 clean blocks (exits) -> tab -> control break.
    for _r in 0..4 {
        for _k in 0..8 {
            v.push(b'a');
            v.push(b'b');
            v.push(b'\t')
        }
        v.push(b'\n');
    }
    for _k in 0..(15 * 64) {
        v.push(b'p')
    }
    v.push(b'\t');
    v.push(b'q');
    v.push(b'\n');
    for _k in 0..(17 * 64) {
        v.push(b'r')
    }
    v.push(b'\t');
    v.push(b'\x0b');
    v.push(b'\t');
    v.push(b'\x00');
    v.push(b'\x7f');
    v.push(b's');
    v.push(b'\n');
    for _r in 0..20 {
        v.push(b'x');
        v.push(b'\t');
        v.push(b'\t');
        v.push(b'\t');
        v.push(b'y');
        v.push(b'\t');
        for _k in 0..10 {
            v.push(b'z')
        }
    }
    v.push(b'\n');
    let data: &[u8] = &v;
    let want_c: Counts = ref_counts(data, w_lwcl, Encoding::Single);
    let want_u: Counts = ref_counts(data, w_ml, Encoding::Utf8);
    let mut cc: Counts = Counts::new(Encoding::Single);
    let mut cu: Counts = Counts::new(Encoding::Utf8);
    scan(&mut cc, data, w_lwcl);
    scan(&mut cu, data, w_ml);
    let fc: Counts = finish(&mut cc, w_lwcl);
    let fu: Counts = finish(&mut cu, w_ml);
    assert!(fc.lines == want_c.lines && fc.words == want_c.words && fc.max_line == want_c.max_line);
    assert!(fu.max_line == want_u.max_line && fu.chars == want_u.chars);
    // Saturation near u64.MAX must match step-by-step saturating reference without wrapping.
    let starts: [usize; 4] = [
        usize::MAX - 2048,
        usize::MAX - 64,
        usize::MAX - 1,
        usize::MAX,
    ];
    for si in 0..4 {
        let mut cs: Counts = Counts::new(Encoding::Single);
        cs.linepos = starts[si];
        scan(&mut cs, data, w_l);
        let fs: Counts = finish(&mut cs, w_l);
        let mut rs: Counts = Counts::new(Encoding::Single);
        rs.linepos = starts[si];
        for i in 0..data.len() {
            step(&mut rs, data[i], w_l)
        }
        let fr: Counts = finish(&mut rs, w_l);
        assert!(fs.max_line == fr.max_line && fs.linepos == fr.linepos);
    }
}
