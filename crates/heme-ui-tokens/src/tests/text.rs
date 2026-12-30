//! `pkg/ui_tokens/text_tests.blood`.
use crate::*;

#[test]
fn no_room_fits_nothing_whichever_end_gives_way() {
rt::testing::check(|| {
for &cut in [Cut::Right, Cut::Left, Cut::Middle].iter() {
assert!(fit("toolong", 0, cut) == "" && fit("", 0, cut) == "");
}
Ok(())
});
}

#[test]
fn a_text_that_fits_is_whole_and_one_that_does_not_keeps_one_where_it_was_cut() {
rt::testing::check(|| {
assert_eq!(&*fit("short", 5, Cut::Middle), "short");
assert_eq!(&*fit("toolong", 1, Cut::Middle), "…");
assert_eq!(&*fit("one two three", 9, Cut::Right), "one two…");
assert_eq!(&*fit("one two three", 8, Cut::Left), "…o three");
assert_eq!(&*fit("one two three", 7, Cut::Left), "…three");
assert_eq!(&*fit("one two three", 7, Cut::Middle), "one…ree");
Ok(())
});
}

#[test]
fn a_wide_or_combined_cluster_is_kept_whole_or_dropped_whole() {
rt::testing::check(|| {
assert_eq!(&*fit("ab東京", 5, Cut::Right), "ab東…");
assert_eq!(&*fit("ab東京", 4, Cut::Right), "ab…");
assert_eq!(&*fit("ab東京", 4, Cut::Left), "…京");
assert_eq!(&*fit("e\u{301}tude", 3, Cut::Right), "e\u{301}t…");
Ok(())
});
}

#[test]
fn space_followed_by_combining_mark_is_never_split_by_trim_fit_or_wrap_break() {
rt::testing::check(|| {
let s: Str = Str::lit("abc \u{301}x");
// Cluster boundaries: [0,1) 'a', [1,2) 'b', [2,3) 'c', [3,6) " \u{301}", [6,7) 'x'.
let tr: Trim = trim(&s, 0, s.len() as u64, 3, Cut::Left);
assert!(tr.dots && tr.tail == 3);
assert_eq!(&*fit(&s, 3, Cut::Left), "… \u{301}x");
let w: Str = Str::lit("a \u{301}b");
let b1: LineBreak = wrap_break(&w, 0, w.len() as u64, 1);
assert!(b1.end == 1 && b1.next == 1 && b1.cols == 1);
let b2: LineBreak = wrap_break(&w, b1.next, w.len() as u64, 1);
assert!(b2.end == 4 && b2.next == 4 && b2.cols == 1);
let b3: LineBreak = wrap_break(&w, b2.next, w.len() as u64, 1);
assert!(b3.end == 5 && b3.next == 5 && b3.cols == 1);
// max_cols == 0 also advances by full cluster, never inside " \u{301}".
let b0: LineBreak = wrap_break(&w, 1, w.len() as u64, 0);
assert!(b0.end == 1 && b0.next == 4 && b0.cols == 0);
Ok(())
});
}

#[test]
fn width_zero_returns_empty_string_even_for_zero_cell_combining_marks() {
rt::testing::check(|| {
for &cut in [Cut::Right, Cut::Left, Cut::Middle].iter() {
assert_eq!(&*fit("\u{301}", 0, cut), "");
let tr: Trim = trim("\u{301}", 0, 2, 0, cut);
assert!(!tr.dots && tr.head == 0 && tr.tail == 2);
}
Ok(())
});
}

#[test]
fn next_wrapped_line_drops_cr_before_lf_but_preserves_a_bare_trailing_cr_at_eof() {
rt::testing::check(|| {
let mut at1: u64 = 0;
let l1: TextLine = next_wrapped_line("x\r", 12, &mut at1);
assert!(l1.start == 0 && l1.end == 2 && at1 == 3);
let mut at2: u64 = 0;
let l2: TextLine = next_wrapped_line("x\r\ny", 12, &mut at2);
assert!(l2.start == 0 && l2.end == 1 && at2 == 3);
let l3: TextLine = next_wrapped_line("x\r\ny", 12, &mut at2);
assert!(l3.start == 3 && l3.end == 4 && at2 == 5);
Ok(())
});
}

#[test]
fn wrap_break_caps_leading_space_scan_at_col_0_and_keeps_combining_marks_intact_at_cutoff() {
rt::testing::check(|| {
let mut sp: Str = Str::with_capacity(65536);
for _i in 0..65536u64 {
sp.push_str(" ");
}
let mut at: u64 = 0;
let mut count: u64 = 0;
while at < sp.len() as u64 {
let b: LineBreak = wrap_break(&sp, at, sp.len() as u64, 1);
assert!(b.cols == 1 && b.end == at + 1 && b.next == at + 1);
at = b.next;
count += 1;
}
assert_eq!(count, 65536);
// Combining mark right at the cutoff (bytes: 0:' ', 1:' ', 2..5:" \u{301}", 5:'x').
let s: Str = Str::lit("   \u{301}x");
let b1: LineBreak = wrap_break(&s, 0, s.len() as u64, 2);
assert!(b1.end == 2 && b1.next == 2 && b1.cols == 2);
let b2: LineBreak = wrap_break(&s, b1.next, s.len() as u64, 2);
assert!(b2.end == 6 && b2.next == 6 && b2.cols == 2);
let s2: Str = Str::lit("  \u{301}x");
let c1: LineBreak = wrap_break(&s2, 0, s2.len() as u64, 1);
assert!(c1.end == 1 && c1.next == 1 && c1.cols == 1);
let c2: LineBreak = wrap_break(&s2, c1.next, s2.len() as u64, 1);
assert!(c2.end == 4 && c2.next == 4 && c2.cols == 1);
Ok(())
});
}

#[test]
fn str_width_with_matches_opentui_devanagari_vedic_hangul_filler_and_4_width_methods() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
// All 9 previously diverging rows from OpenTUI's text-corpus.json
assert_eq!(str_width_with("\u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947}", u), 4);
assert_eq!(str_width_with("\u{0938}\u{0902}\u{0938}\u{094D}\u{0915}\u{0943}\u{0924}\u{093F}", u), 4);
assert_eq!(str_width_with("\u{0915}\u{094D}\u{0924}", u), 2);
assert_eq!(str_width_with("\u{091C}\u{094D}\u{091E}", u), 2);
assert_eq!(str_width_with("\u{0915}\u{094D}\u{200D}\u{0937}", u), 2);
assert_eq!(str_width_with("\u{1CF5}\u{0915}", u), 2);
assert_eq!(str_width_with("Hello \u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947} World", u), 16);
assert_eq!(str_width_with("Hello \u{4E16}\u{754C}! \u{0928}\u{092E}\u{0938}\u{094D}\u{0924}\u{0947} \u{1F64F}", u), 19);
assert_eq!(str_width_with("a\u{1160}b", u), 2);
assert_eq!(str_width_with("a\u{1160}b", nz), 2);
assert_eq!(str_width_with("a\u{1160}b", uw), 2);
// Non-emoji base + Fitzpatrick modifier stays 1; text-default emoji base widens in Unicode but not UnicodeWide
assert_eq!(str_width_with("a\u{1F3FB}", u), 1);
assert_eq!(str_width_with("\u{261D}\u{1F3FB}", u), 2);
assert_eq!(str_width_with("\u{261D}\u{1F3FB}", uw), 1);
// Devanagari RA after virama (क्र) does not widen beyond 1
assert_eq!(str_width_with("\u{0915}\u{094D}\u{0930}", u), 1);
// VS16 widens width-1 scalar to 2; VS15 keeps width 1
assert_eq!(str_width_with("\u{2764}\u{FE0F}", u), 2);
assert_eq!(str_width_with("\u{2764}\u{FE0E}", u), 1);
// Wcwidth sums individual codepoint widths; NoZwj adds across ZWJ
assert_eq!(str_width_with("\u{1F468}\u{200D}\u{1F469}", wc), 4);
assert_eq!(str_width_with("\u{1F468}\u{200D}\u{1F469}", nz), 4);
assert_eq!(str_width_with("\u{1F468}\u{200D}\u{1F469}", u), 2);
// Regional indicator flag pairs stay width 2 (not 4) across Unicode, Wcwidth, NoZwj, and UnicodeWide
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}", u), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}", wc), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}", nz), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}", uw), 2);
// Tab width parameter
assert_eq!(str_width_range_with("a\tb", 0, 3, u, 4), 6);
assert_eq!(str_width_with("a\tb", u), 2);
Ok(())
});
}

#[test]
fn nozwj_splits_across_zwj_consistently_and_trim_with_wrap_break_with_fit_with_obey_widthmethod() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
// NoZwj sums independent segments around U+200D (matches draw.blood splitting)
assert_eq!(str_width_with("\u{0915}\u{094D}\u{200D}\u{0930}", nz), 2);
assert_eq!(str_width_with("\u{2764}\u{FE0F}\u{200D}\u{1F525}", nz), 4);
assert_eq!(str_width_with("\u{1F468}\u{200D}", nz), 2);
assert_eq!(str_width_with("\u{1F1FA}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}", wc), 1);
let fam: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}");
let tr_u = trim_with(&fam, 0, fam.len() as u64, 2, Cut::Right, u);
assert!(!tr_u.dots && tr_u.head == fam.len() as u64);
let tr_wc = trim_with(&fam, 0, fam.len() as u64, 2, Cut::Right, wc);
assert!(tr_wc.dots && tr_wc.head == 0);
assert_eq!(&*fit_with(&fam, 2, Cut::Right, wc), "…");
assert_eq!(&*fit_with(&fam, 6, Cut::Right, wc), &*fam);
let line: Str = Str::lit("hi ");
let mut both: Str = Str::with_capacity(line.len() + fam.len());
both.push_str(&line);
both.push_str(&fam);
let wb_u = wrap_break_with(&both, 0, both.len() as u64, 6, u);
assert!(wb_u.end == both.len() as u64 && wb_u.cols == 5);
let wb_wc = wrap_break_with(&both, 0, both.len() as u64, 6, wc);
assert!(wb_wc.end == 2 && wb_wc.cols == 2 && wb_wc.next == 3);
Ok(())
});
}

#[test]
fn nozwj_and_str_width_range_with_stay_strictly_bounded_within_slice_and_linear_on_long_zwj_chains() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let nz = WidthMethod::NoZwj;
// Multi-scalar ZWJ pieces must not peek past U+200D
assert_eq!(str_width_with("\u{2764}\u{FE0E}\u{200D}\u{1F525}", nz), 3);
assert_eq!(str_width_with("\u{1F441}\u{FE0E}\u{200D}\u{1F5E8}\u{FE0E}", nz), 2);
assert_eq!(str_width_with("\u{2764}\u{FE0E}\u{200D}\u{1F525}", u), 2);
// Truncated Unicode prefixes must not include excluded trailing scalars
assert_eq!(str_width_range_with("\u{2764}\u{FE0E}\u{200D}\u{1F525}", 0, 6, u, 0), 1);
assert_eq!(str_width_range_with("e\u{0301}\u{FE0F}", 0, 3, u, 0), 1);
// Non-ZWJ Fitzpatrick text-default base stays 2 in Unicode
assert_eq!(str_width_with("\u{261D}\u{1F3FB}", u), 2);
// Long chain of skin-toned emoji joined by ZWJ stays O(N)
let mut buf = Bytes::with_capacity(22000);
for i in 0u64..1500 {
if i > 0 {
rt::push_bytes(&mut buf, "\u{200D}".as_bytes());
}
rt::push_bytes(&mut buf, "\u{1F468}\u{1F3FB}".as_bytes());
}
let chain = rt::text::from_utf8_lossy(&buf);
assert_eq!(str_width_with(&chain, nz), 3000);
Ok(())
});
}

#[test]
fn str_width_range_with_and_cluster_width_with_match_on_identical_prefixes_split_mid_codepoint() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let uw = WidthMethod::UnicodeWide;
let nz = WidthMethod::NoZwj;
let wc = WidthMethod::Wcwidth;
// Bytes [0..3] are identical (0x23 0xEF 0xB8) even though byte 3 differs (0x8E vs 0x8F)
assert_eq!(str_width_range_with("#\u{FE0E}", 0, 3, u, 0), str_width_range_with("#\u{FE0F}", 0, 3, u, 0));
assert_eq!(str_width_range_with("#\u{FE0E}", 0, 3, uw, 0), str_width_range_with("#\u{FE0F}", 0, 3, uw, 0));
assert_eq!(str_width_range_with("#\u{FE0E}", 0, 3, nz, 0), str_width_range_with("#\u{FE0F}", 0, 3, nz, 0));
assert_eq!(str_width_range_with("#\u{FE0E}", 0, 3, wc, 0), str_width_range_with("#\u{FE0F}", 0, 3, wc, 0));
// Cut inside the first scalar: lone 0xE4 decodes as U+FFFD (width 1, matching cluster_at)
assert_eq!(str_width_range_with("\u{4E2D}", 0, 1, u, 0), 1);
assert_eq!(cluster_width_with("\u{4E2D}", 0, 1, u), 1);
assert_eq!(cluster_width_with("#\u{FE0F}", 0, 2, u), 1);
assert_eq!(cluster_width_with("\u{2764}\u{FE0F}", 0, 4, u), 1);
Ok(())
});
}

#[test]
fn next_wrapped_line_wraps_crlf_paragraphs_trailing_spaces_empty_lines_and_bare_cr_accurately() {
rt::testing::check(|| {
let s1: Str = Str::lit("abcd efgh\r\nij\r\n");
let mut at1: u64 = 0;
let a1: TextLine = next_wrapped_line(&s1, 6, &mut at1);
assert!(a1 == (TextLine { start: 0, end: 4, cols: 4 }) && at1 == 5);
let a2: TextLine = next_wrapped_line(&s1, 6, &mut at1);
assert!(a2 == (TextLine { start: 5, end: 9, cols: 4 }) && at1 == 11);
let a3: TextLine = next_wrapped_line(&s1, 6, &mut at1);
assert!(a3 == (TextLine { start: 11, end: 13, cols: 2 }) && at1 == 15);
let a4: TextLine = next_wrapped_line(&s1, 6, &mut at1);
assert!(a4 == (TextLine { start: 15, end: 15, cols: 0 }) && at1 == 16);
let a5: TextLine = next_wrapped_line(&s1, 6, &mut at1);
assert!(a5 == (TextLine { start: 15, end: 15, cols: 0 }) && at1 == 16);
// Trailing space before CRLF is kept when it fits and dropped when the run overflows.
let s2: Str = Str::lit("ab \r\ncd");
let mut at2: u64 = 0;
let b1: TextLine = next_wrapped_line(&s2, 3, &mut at2);
assert!(b1 == (TextLine { start: 0, end: 3, cols: 3 }) && at2 == 5);
let b2: TextLine = next_wrapped_line(&s2, 3, &mut at2);
assert!(b2 == (TextLine { start: 5, end: 7, cols: 2 }) && at2 == 8);
let s3: Str = Str::lit("ab  \r\ncd");
let mut at3: u64 = 0;
let c1: TextLine = next_wrapped_line(&s3, 3, &mut at3);
assert!(c1 == (TextLine { start: 0, end: 2, cols: 2 }) && at3 == 6);
let c2: TextLine = next_wrapped_line(&s3, 3, &mut at3);
assert!(c2 == (TextLine { start: 6, end: 8, cols: 2 }) && at3 == 9);
// Leading spaces overflowing before CRLF split across lines and still consume the CRLF.
let s4: Str = Str::lit("   \r\nx");
let mut at4: u64 = 0;
let d1: TextLine = next_wrapped_line(&s4, 2, &mut at4);
assert!(d1 == (TextLine { start: 0, end: 2, cols: 2 }) && at4 == 2);
let d2: TextLine = next_wrapped_line(&s4, 2, &mut at4);
assert!(d2 == (TextLine { start: 2, end: 3, cols: 1 }) && at4 == 5);
let d3: TextLine = next_wrapped_line(&s4, 2, &mut at4);
assert!(d3 == (TextLine { start: 5, end: 6, cols: 1 }) && at4 == 7);
// Empty CRLF, double CR before LF, and mid-paragraph bare CR stay exact.
let s5: Str = Str::lit("\r\na\r\r\nb\rc");
let mut at5: u64 = 0;
let e1: TextLine = next_wrapped_line(&s5, 10, &mut at5);
assert!(e1 == (TextLine { start: 0, end: 0, cols: 0 }) && at5 == 2);
let e2: TextLine = next_wrapped_line(&s5, 10, &mut at5);
assert!(e2 == (TextLine { start: 2, end: 4, cols: 1 }) && at5 == 6);
let e3: TextLine = next_wrapped_line(&s5, 10, &mut at5);
assert!(e3 == (TextLine { start: 6, end: 9, cols: 2 }) && at5 == 10);
// max_cols == 0 returns each unwrapped paragraph, stripping CR only before LF.
let s6: Str = Str::lit("ab\r\ncd\r");
let mut at6: u64 = 0;
let f1: TextLine = next_wrapped_line(&s6, 0, &mut at6);
assert!(f1 == (TextLine { start: 0, end: 2, cols: 2 }) && at6 == 4);
let f2: TextLine = next_wrapped_line(&s6, 0, &mut at6);
assert!(f2 == (TextLine { start: 4, end: 7, cols: 2 }) && at6 == 8);
Ok(())
});
}

#[test]
fn next_wrapped_line_wraps_a_long_single_paragraph_identically_to_wrap_break() {
rt::testing::check(|| {
let words: u64 = 4000;
let mut para: Str = Str::with_capacity((words * 5) as usize);
for _i in 0u64..words {
para.push_str("abcd ");
}
let mut at: u64 = 0;
let mut lines: u64 = 0;
while at <= para.len() as u64 {
let start: u64 = at;
let got: TextLine = next_wrapped_line(&para, 10, &mut at);
let want: LineBreak = wrap_break(&para, start, para.len() as u64, 10);
assert!(got.start == start && got.end == want.end && got.cols == want.cols);
lines += 1;
}
assert!(lines == 2000 && at == para.len() as u64 + 1);
let run_len: u64 = 4096;
let mut run: Str = Str::with_capacity((run_len + 3) as usize);
for _i in 0u64..run_len {
run.push_str("x");
}
run.push_str("\r\nz");
let mut r_at: u64 = 0;
let mut r_lines: u64 = 0;
let mut last: TextLine = TextLine { start: 0, end: 0, cols: 0 };
while r_at <= run.len() as u64 {
last = next_wrapped_line(&run, 1, &mut r_at);
r_lines += 1;
}
assert_eq!(r_lines, run_len + 1);
assert!(last == (TextLine { start: run_len + 2, end: run_len + 3, cols: 1 }));
assert_eq!(r_at, run.len() as u64 + 1);
Ok(())
});
}

#[test]
fn next_wrapped_line_width_at_zero_matches_unicode_wrap_trim_keeps_prepend_plus_space_intact_and_bounds_clamp() {
rt::testing::check(|| {
let mut at0: u64 = 0;
let mut atw: u64 = 0;
let u0 = next_wrapped_line("\u{1160}", 0, &mut at0);
let uw = next_wrapped_line("\u{1160}", 100, &mut atw);
assert!(u0 == uw);
assert_eq!(u0.cols, 0);
let mut d0_at: u64 = 0;
let mut dw_at: u64 = 0;
let conj = "\u{0915}\u{094D}\u{0924}";
let d0 = next_wrapped_line(conj, 0, &mut d0_at);
let dw = next_wrapped_line(conj, 100, &mut dw_at);
assert!(d0 == dw);
// U+0600 (Prepend) joins to the following ASCII space as one 3-byte cluster; right/middle cuts keep it whole.
let ps = "\u{0600} abcd";
let tr = trim(ps, 0, ps.len() as u64, 2, Cut::Right);
assert!(tr == (Trim { head: 3, tail: ps.len() as u64, dots: true }));
let tm = trim(ps, 0, ps.len() as u64, 3, Cut::Middle);
assert!(tm == (Trim { head: 3, tail: ps.len() as u64 - 1, dots: true }));
// A second standalone ASCII space after the Prepend+space cluster is still trimmed at the cut.
let ps2 = "\u{0600}  abcd";
let tr2 = trim(ps2, 0, ps2.len() as u64, 3, Cut::Right);
assert!(tr2 == (Trim { head: 3, tail: ps2.len() as u64, dots: true }));
// Past-end and reversed ranges normalize cleanly before every branch.
assert!(trim_with("abc", 0, 99, 0, Cut::Right, WidthMethod::Unicode) == (Trim { head: 0, tail: 3, dots: false }));
assert!(trim_with("abc", 5, 2, 10, Cut::Right, WidthMethod::Unicode) == (Trim { head: 2, tail: 2, dots: false }));
assert!(wrap_break("abc", 0, 99, 10) == (LineBreak { end: 3, next: 3, cols: 3 }));
assert!(wrap_break("abc", 5, 2, 10) == (LineBreak { end: 2, next: 2, cols: 0 }));
assert_eq!(cluster_width_with("a", 0, 99, WidthMethod::Unicode), 1);
// str_width_range_with saturates cleanly at std.u64.MAX on huge tab widths and following clusters.
let max_u64: u64 = u64::MAX;
assert_eq!(str_width_range_with("\t", 0, 1, WidthMethod::Unicode, max_u64), max_u64);
assert_eq!(str_width_range_with("\ta", 0, 2, WidthMethod::Unicode, max_u64), max_u64);
assert_eq!(str_width_range_with("\t\t", 0, 2, WidthMethod::Unicode, max_u64), max_u64);
assert_eq!(str_width_range_with("\t😀", 0, 5, WidthMethod::Unicode, max_u64), max_u64);
assert_eq!(str_width_range_with("a\tb", 0, 3, WidthMethod::Unicode, 4), 6);
assert_eq!(str_width_range_with("a\tb", 0, 3, WidthMethod::Unicode, max_u64 - 1), max_u64);
// trim_with treats a space whose combining mark lies outside `to` as a standalone trimmable space.
let sp_comb: Str = Str::lit("a \u{0301}");
assert!(trim(&sp_comb, 0, 2, 2, Cut::Right) == (Trim { head: 2, tail: 2, dots: false }));
let sp_comb2: Str = Str::lit("ab \u{0301}");
assert!(trim(&sp_comb2, 0, 3, 2, Cut::Right) == (Trim { head: 1, tail: 3, dots: true }));
Ok(())
});
}

#[test]
fn r5_oversized_cluster_drops_following_standalone_spaces_and_unicodewide_exceptions_match_doc() {
rt::testing::check(|| {
// 1. Oversized cluster followed by trailing space at EOF drops the space instead of yielding a blank line.
let mut at1: u64 = 0;
let s1: Str = Str::lit("界 ");
let l1: TextLine = next_wrapped_line(&s1, 1, &mut at1);
assert!(l1 == (TextLine { start: 0, end: 3, cols: 2 }));
assert_eq!(at1, s1.len() as u64 + 1);
// Oversized cluster followed by spaces and another word yields two lines with no blank row between them.
let mut at2: u64 = 0;
let s2: Str = Str::lit("界   x");
let a1: TextLine = next_wrapped_line(&s2, 1, &mut at2);
assert!(a1 == (TextLine { start: 0, end: 3, cols: 2 }) && at2 == 6);
let a2: TextLine = next_wrapped_line(&s2, 1, &mut at2);
assert!(a2 == (TextLine { start: 6, end: 7, cols: 1 }) && at2 == s2.len() as u64 + 1);
// Respects limit and preserves space+combining-mark clusters.
let wb_lim: LineBreak = wrap_break("界  x", 0, 4, 1);
assert!(wb_lim == (LineBreak { end: 3, next: 4, cols: 2 }));
let s_mk: Str = Str::lit("界 \u{0301}");
let wb_mk: LineBreak = wrap_break(&s_mk, 0, s_mk.len() as u64, 1);
assert!(wb_mk == (LineBreak { end: 3, next: 3, cols: 2 }));
let s_nl: Str = Str::lit("界 \nx");
let mut at3: u64 = 0;
let n1: TextLine = next_wrapped_line(&s_nl, 1, &mut at3);
let n2: TextLine = next_wrapped_line(&s_nl, 1, &mut at3);
assert!(n1 == (TextLine { start: 0, end: 3, cols: 2 }));
assert!(n2 == (TextLine { start: 5, end: 6, cols: 1 }) && at3 == s_nl.len() as u64 + 1);
// 2. UnicodeWide pinned exceptions in measurement and wrapping:
// Fitzpatrick on ASCII/text-default base, Devanagari RA after virama/linker, Hangul L+V.
let uw = WidthMethod::UnicodeWide;
assert_eq!(str_width_with("a🏻", uw), 1);
assert_eq!(str_width_with("☝🏻", uw), 1);
assert_eq!(str_width_with("\u{0915}\u{094D}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{0915}\u{094D}\u{200D}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{1100}\u{1160}", uw), 2);
let pair: Str = Str::lit("a🏻b");
assert!(wrap_break_with(&pair, 0, pair.len() as u64, 2, uw) == (LineBreak { end: pair.len() as u64, next: pair.len() as u64, cols: 2 }));
let kra: Str = Str::lit("\u{0915}\u{094D}\u{0930}b");
assert!(wrap_break_with(&kra, 0, kra.len() as u64, 2, uw) == (LineBreak { end: kra.len() as u64, next: kra.len() as u64, cols: 2 }));
Ok(())
});
}

#[test]
fn unicodewide_widens_zero_width_starters_with_nonzero_followers_and_unicode_widens_u_0978_u_097f_and_u_11b0a() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
// Leading zero-width linker + consonant (one 6-byte cluster) widens to 2 only in UnicodeWide.
let vk: Str = Str::lit("\u{094D}\u{0915}");
assert_eq!(str_width_with(&vk, uw), 2);
assert_eq!(cluster_width_with(&vk, 0, 6, uw), 2);
assert_eq!(str_width_with(&vk, u), 1);
assert_eq!(str_width_with(&vk, wc), 1);
assert_eq!(str_width_with(&vk, nz), 1);
let vkx: Str = Str::lit("\u{094D}\u{0915}x");
assert!(wrap_break_with(&vkx, 0, vkx.len() as u64, 2, uw) == (LineBreak { end: 6, next: 6, cols: 2 }));
// Intervening extender, zero-width + spacing mark, Prepend + Vedic linker, and zero-width V+V.
assert_eq!(str_width_with("\u{094D}\u{0308}\u{0915}", uw), 2);
assert_eq!(str_width_with("\u{094D}\u{0308}\u{0915}", u), 1);
assert_eq!(str_width_with("\u{0301}\u{093E}", uw), 2);
assert_eq!(str_width_with("\u{0301}\u{093E}", u), 1);
assert_eq!(str_width_with("\u{0600}\u{1CF5}", uw), 2);
assert_eq!(str_width_with("\u{0600}\u{1CF5}", u), 1);
assert_eq!(str_width_with("\u{1161}\u{1160}", uw), 0);
assert_eq!(str_width_with("\u{1161}\u{1160}", u), 0);
assert_eq!(str_width_with("\u{0301}\u{0308}", uw), 0);
// RA after virama remains excluded (1 cell); chained conjunct stays at 2 rather than inflating to 3.
assert_eq!(str_width_with("\u{094D}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{094D}\u{0930}", u), 1);
assert_eq!(str_width_with("\u{094D}\u{200D}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{094D}\u{0915}\u{094D}\u{0924}", uw), 2);
assert_eq!(str_width_with("\u{094D}\u{0915}\u{094D}\u{0924}", u), 2);
assert_eq!(str_width_with("\u{094D}\u{0915}\u{094D}\u{0930}", uw), 2);
assert_eq!(str_width_with("\u{094D}\u{0915}\u{094D}\u{0930}", u), 1);
// All Devanagari InCB=Consonant additions in U+0978..=U+097F and Extended-A U+11B0A widen to 2 in Unicode.
for &s in ["\u{0915}\u{094D}\u{0978}", "\u{0915}\u{094D}\u{0979}", "\u{0915}\u{094D}\u{097A}", "\u{0915}\u{094D}\u{097B}", "\u{0915}\u{094D}\u{097C}", "\u{0915}\u{094D}\u{097D}", "\u{0915}\u{094D}\u{097E}", "\u{0915}\u{094D}\u{097F}"].iter() {
assert_eq!(rt::text::cluster_bounded(s, 0, 9).end, 9);
assert_eq!(str_width_with(s, u), 2);
}
assert_eq!(rt::text::cluster_bounded("\u{0915}\u{094D}\u{11B0A}", 0, 10).end, 10);
assert_eq!(str_width_with("\u{0915}\u{094D}\u{11B0A}", u), 2);
assert_eq!(str_width_with("\u{1CF5}\u{0978}", u), 2);
assert_eq!(str_width_with("\u{1CF6}\u{097F}", u), 2);
assert_eq!(str_width_with("\u{1CF5}\u{11B0A}", u), 2);
// Adjacent non-consonants U+0977 and U+11B09 stay at width 1 when measured as one span.
assert_eq!(cluster_width_with("\u{0915}\u{094D}\u{0977}", 0, 9, u), 1);
assert_eq!(cluster_width_with("\u{0915}\u{094D}\u{11B09}", 0, 10, u), 1);
Ok(())
});
}

#[test]
fn left_and_middle_cuts_drop_trailing_clusters_that_would_join_or_widen_the_ellipsis() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
for &m in [u, wc, nz, uw].iter() {
let left_vs16: Str = fit_with("x\u{AD}\u{FE0F}", 1, Cut::Left, m);
assert_eq!(&*left_vs16, "…");
assert!(str_width_with(&left_vs16, m) <= 1);
let mid_vs16: Str = fit_with("x\u{AD}\u{FE0F}", 1, Cut::Middle, m);
assert_eq!(&*mid_vs16, "…");
assert!(str_width_with(&mid_vs16, m) <= 1);
}
assert_eq!(&*fit("x\u{AD}\u{FE0F}", 2, Cut::Left), "x\u{AD}\u{FE0F}");
assert_eq!(&*fit("x\u{AD}\u{FE0F}y", 2, Cut::Left), "…y");
assert_eq!(&*fit("ab\u{AD}\u{FE0F}c", 3, Cut::Middle), "a…c");
assert_eq!(&*fit("x\u{AD}\u{0301}\u{FE0F}y", 2, Cut::Left), "…y");
assert_eq!(&*fit("x\u{AD}\u{FE0F} y", 3, Cut::Left), "…y");
assert_eq!(&*fit("x\u{AD}\u{0301}y", 2, Cut::Left), "…y");
assert_eq!(&*fit("x\u{AD}\u{094D}\u{0915}y", 3, Cut::Left), "…y");
assert_eq!(&*fit("x\u{AD}\u{200D}\u{1F680}", 3, Cut::Left), "…\u{1F680}");
assert_eq!(&*fit("x\u{AD} \u{0301}y", 3, Cut::Left), "… \u{0301}y");
// Truncated multi-byte byte at the tail boundary decodes lossily as U+FFFD (does not join `…`).
assert!(trim_with("x\u{AD}\u{FE0F}", 0, 4, 2, Cut::Left, u) == (Trim { head: 0, tail: 3, dots: true }));
assert!(trim_with("x\u{AD}\u{FE0F}", 0, 4, 1, Cut::Left, u) == (Trim { head: 0, tail: 4, dots: true }));
Ok(())
});
}

#[test]
fn standalone_regional_indicator_keeps_width_1_before_non_widening_selectors_while_flag_pairs_stay_2() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
assert_eq!(str_width_with("\u{1F1FA}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{FE0E}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{FE0E}", wc), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{FE0E}", nz), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{FE0E}", uw), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{0301}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{200D}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{1F3FB}", u), 1);
assert_eq!(str_width_with("\u{1F1FA}\u{FE0F}", u), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}", u), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{1F1F8}\u{FE0E}", u), 2);
assert_eq!(str_width_with("\u{1F1FA}\u{094D}\u{0915}", u), 2);
assert_eq!(str_width_with("\u{0600}\u{6F22}", u), 2);
assert_eq!(&*fit("\u{1F1FA}\u{FE0E}", 1, Cut::Right), "\u{1F1FA}\u{FE0E}");
Ok(())
});
}

/// Asserts `str_width_with`, `str_width_range_with` (inside `"x...y"`), and — when `s` is empty or
/// a single grapheme cluster — `cluster_width_with` match `(u, wc, nz, uw)`.
pub(crate) fn assert_width_matrix(s: &str, u_w: u64, wc_w: u64, nz_w: u64, uw_w: u64) {
let wrapped: Str = rt::str_concat("x", &rt::str_concat(s, "y"));
let end: u64 = 1 + s.len() as u64;
let single: bool = s.is_empty() || rt::text::cluster_bounded(s, 0, s.len() as u64).end == s.len() as u64;
let methods: [WidthMethod; 4] = [WidthMethod::Unicode, WidthMethod::Wcwidth, WidthMethod::NoZwj, WidthMethod::UnicodeWide];
let wants: [u64; 4] = [u_w, wc_w, nz_w, uw_w];
for i in 0u64..4 {
let m: WidthMethod = methods[i as usize];
let want: u64 = wants[i as usize];
assert_eq!(str_width_with(s, m), want);
assert_eq!(str_width_range_with(&wrapped, 1, end, m, 4), want);
if single {
assert_eq!(cluster_width_with(s, 0, s.len() as u64, m), want);
}
}
}

#[test]
fn regional_indicators_accents_presentation_selectors_joiners_and_modifiers_across_all_width_methods() {
rt::testing::check(|| {
let methods: [WidthMethod; 4] = [WidthMethod::Unicode, WidthMethod::Wcwidth, WidthMethod::NoZwj, WidthMethod::UnicodeWide];
// Non-vacuous precondition: stdlib joins a lone RI + combining acute into one width-2 cluster,
// so preserving width 1 requires `cluster_width_joined` to keep `scalar_width` over `base_w`.
assert_eq!(rt::text::cluster_bounded("\u{1F1FA}\u{0301}", 0, 6).end, 6);
assert_eq!(rt::text::grapheme_width("\u{1F1FA}\u{0301}"), 2);
// Empty and reversed cluster slices.
assert_width_matrix("", 0, 0, 0, 0);
for &m in methods.iter() {
assert_eq!(cluster_width_with("", 0, 0, m), 0);
assert_eq!(cluster_width_with("\u{1F1FA}", 4, 4, m), 0);
assert_eq!(cluster_width_with("\u{1F1FA}", 4, 0, m), 0);
}
// Single regional indicator alone and with zero-width marks / selectors / joiners.
assert_width_matrix("\u{1F1FA}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{0301}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{0300}\u{0301}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{FE0E}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{FE0F}", 2, 1, 2, 2);
assert_width_matrix("\u{1F1FA}\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{200C}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{034F}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{200B}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{E0100}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{20E3}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{E0067}\u{E0062}\u{E007F}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{0301}\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{200D}\u{0301}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{FE0E}\u{0301}\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{200D}\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{1F1FA}\u{200D}\u{FE0F}", 2, 1, 1, 2);
assert_width_matrix("\u{1F1FA}\u{1F3FB}", 1, 3, 1, 1);
// Every regional indicator scalar (U+1F1E6..=U+1F1FF) and adjacent non-RI boundaries.
for cp in 0x1F1E6u32..0x1F200 {
assert_eq!(rt::text::char_width(rt::text::Char(cp)), 2);
assert_eq!(scalar_width(cp), 1);
let ri: Str = rt::text::from_scalar(cp);
assert_width_matrix(&rt::str_concat(&ri, "\u{0301}"), 1, 1, 1, 1);
assert_width_matrix(&rt::str_concat(&ri, "\u{FE0E}"), 1, 1, 1, 1);
assert_width_matrix(&rt::str_concat(&ri, "\u{200D}"), 1, 1, 1, 1);
}
assert_width_matrix("\u{1F1E5}\u{0301}", 1, 1, 1, 1);
assert_width_matrix("\u{1F200}\u{0301}", 2, 2, 2, 2);
// Paired, odd, even, and mark-separated regional indicators.
assert_eq!(rt::text::cluster_bounded("\u{1F1FA}\u{1F1F8}", 0, 8).end, 8);
assert_eq!(rt::text::grapheme_count("\u{1F1FA}\u{0301}\u{1F1F8}"), 2);
assert_eq!(rt::text::grapheme_count("\u{1F1FA}\u{200D}\u{1F1F8}"), 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1E6}\u{1F1FF}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{0301}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{FE0E}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{FE0F}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{200D}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{200C}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F3FB}", 2, 4, 2, 2);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F1EF}", 3, 3, 3, 3);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{0301}", 3, 3, 3, 3);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{FE0E}", 3, 3, 3, 3);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{200D}", 3, 3, 3, 3);
assert_width_matrix("\u{1F1FA}\u{1F1F8}\u{1F1EF}\u{1F1F5}", 4, 4, 4, 4);
assert_width_matrix("\u{1F1FA}\u{0301}\u{1F1F8}", 2, 2, 2, 2);
assert_width_matrix("\u{1F1FA}\u{200D}\u{1F1F8}", 2, 2, 2, 2);
// Accents, text/emoji presentation, ZWJ sequences, trailing joiners, and skin-tone modifiers.
assert_width_matrix("e\u{0301}", 1, 1, 1, 1);
assert_width_matrix("\u{6F22}\u{0301}", 2, 2, 2, 2);
assert_width_matrix("\u{2764}\u{FE0E}", 1, 1, 1, 1);
assert_width_matrix("\u{2764}\u{FE0F}", 2, 1, 2, 2);
assert_width_matrix("\u{1F600}\u{FE0E}", 2, 2, 2, 2);
assert_width_matrix("\u{1F600}\u{FE0F}", 2, 2, 2, 2);
assert_width_matrix("\u{1F468}\u{200D}\u{1F469}", 2, 4, 4, 2);
assert_width_matrix("\u{2764}\u{200D}\u{1F525}", 2, 3, 3, 2);
assert_width_matrix("a\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{2764}\u{200D}", 1, 1, 1, 1);
assert_width_matrix("\u{1F468}\u{200D}", 2, 2, 2, 2);
assert_width_matrix("a\u{1F3FB}", 1, 3, 1, 1);
assert_width_matrix("\u{261D}\u{1F3FB}", 2, 3, 2, 1);
assert_width_matrix("\u{1F44B}\u{1F3FB}", 2, 4, 2, 2);
// Wrapping and truncation callers agree on width 1 for lone RI + zero-width mark.
for &s in ["\u{1F1FA}\u{0301}", "\u{1F1FA}\u{FE0E}", "\u{1F1FA}\u{200D}"].iter() {
let with_x: Str = rt::str_concat(s, "x");
for &m in methods.iter() {
assert_eq!(&*fit_with(s, 1, Cut::Right, m), AsRef::<str>::as_ref(&s));
assert!(trim_with(s, 0, s.len() as u64, 1, Cut::Right, m) == (Trim { head: s.len() as u64, tail: s.len() as u64, dots: false }));
assert!(wrap_break_with(&with_x, 0, with_x.len() as u64, 2, m) == (LineBreak { end: with_x.len() as u64, next: with_x.len() as u64, cols: 2 }));
let mut at: u64 = 0;
assert!(next_wrapped_line_with(&with_x, 2, &mut at, m) == (TextLine { start: 0, end: with_x.len() as u64, cols: 2 }) && at == with_x.len() as u64 + 1);
}
}
Ok(())
});
}

#[test]
fn hangul_fillers_u_3164_u_ffa0_and_u_1160_have_width_0_while_u_115f_stays_width_2() {
rt::testing::check(|| {
// Non-vacuous precondition: stdlib still scores U+3164 and U+FFA0 as 2 and 1.
assert_eq!(rt::text::char_width(rt::text::Char(0x3164)), 2);
assert_eq!(rt::text::char_width(rt::text::Char(0xFFA0)), 1);
let scalars: [(u32, u64); 8] = [(0x3163, 2), (0x3164, 0), (0x3165, 2), (0xFF9F, 1), (0xFFA0, 0), (0xFFA1, 1), (0x115F, 2), (0x1160, 0)];
for &(cp, want) in scalars.iter() {
assert_eq!(za_scalar_width(cp), want);
}
let cases: [(Str, u64); 15] = [(Str::lit("\u{3164}"), 0), (Str::lit("\u{FFA0}"), 0), (Str::lit("a\u{3164}b"), 2), (Str::lit("a\u{FFA0}b"), 2), (Str::lit("a\u{3164}\u{FFA0}b"), 2), (Str::lit("\u{3164}\u{0301}"), 0), (Str::lit("\u{FFA0}\u{0301}"), 0), (Str::lit("\u{3164}\u{FE0F}"), 0), (Str::lit("\u{FFA0}\u{FE0F}"), 0), (Str::lit("\u{0600}\u{3164}"), 1), (Str::lit("\u{0600}\u{FFA0}"), 1), (Str::lit("\u{115F}"), 2), (Str::lit("a\u{115F}b"), 4), (Str::lit("\u{1160}"), 0), (Str::lit("a\u{1160}b"), 2)];
for (s, want) in cases.iter() {
assert_width_matrix(s, *want, *want, *want, *want);
}
assert_width_matrix("\u{0600}\u{3164}\u{FE0F}", 2, 1, 2, 2);
assert_width_matrix("a\u{1160}\u{11A8}b", 2, 2, 2, 2);
assert_width_matrix("\u{1100}\u{1160}\u{11A8}", 2, 2, 2, 2);
let zwj_tail = "\u{2764}\u{200D}\u{1F525}\u{3164}";
assert_eq!(cluster_width_with(zwj_tail, 0, zwj_tail.len() as u64, WidthMethod::Unicode), 2);
let padded = "a\u{3164}\u{FFA0}b";
assert_eq!(&*fit_with(padded, 2, Cut::Right, WidthMethod::Unicode), AsRef::<str>::as_ref(&padded));
assert!(wrap_break_with(padded, 0, padded.len() as u64, 2, WidthMethod::Unicode) == (LineBreak { end: padded.len() as u64, next: padded.len() as u64, cols: 2 }));
Ok(())
});
}

#[test]
fn thai_u_0e33_and_lao_u_0eb3_widen_joined_clusters_to_2_cells_in_unicode_and_nozwj() {
rt::testing::check(|| {
let cases: [(Str, u64, u64, u64, u64); 10] = [(Str::lit("\u{0E33}"), 1, 1, 1, 1), (Str::lit("\u{0EB3}"), 1, 1, 1, 1), (Str::lit("\u{0E01}\u{0E33}"), 2, 2, 2, 2), (Str::lit("\u{0E04}\u{0E33}\u{0E27}\u{0E48}\u{0E32}"), 4, 4, 4, 4), (Str::lit("\u{0E19}\u{0E49}\u{0E33}"), 2, 2, 2, 2), (Str::lit("\u{0E81}\u{0EB3}"), 2, 2, 2, 2), (Str::lit("\u{0E99}\u{0EC9}\u{0EB3}"), 2, 2, 2, 2), (Str::lit("\u{0E01}\u{0E33}\u{0E33}"), 2, 3, 2, 2), (Str::lit("\u{4E2D}\u{0E33}"), 2, 3, 2, 2), (Str::lit("\u{0301}\u{0E33}"), 1, 1, 1, 2)];
for (s, u_w, wc_w, nz_w, uw_w) in cases.iter() {
assert_width_matrix(s, *u_w, *wc_w, *nz_w, *uw_w);
}
// Devanagari gc=Mc spacing mark stays width 1 in Unicode and NoZwj.
assert_width_matrix("\u{0915}\u{093E}", 1, 2, 1, 2);
// Synthetic slice with virama before U+0E33 clears the pending linker.
let synth = "\u{0915}\u{094D}\u{0E33}\u{0937}";
assert_eq!(cluster_width_with(synth, 0, synth.len() as u64, WidthMethod::Unicode), 2);
let lead_virama = "\u{094D}\u{0E33}\u{0937}";
assert_eq!(cluster_width_with(lead_virama, 0, lead_virama.len() as u64, WidthMethod::Unicode), 1);
Ok(())
});
}

#[test]
fn unicodewide_applies_the_ra_after_linker_exception_to_every_unicode_18_incb_linker_scalar() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let uw = WidthMethod::UnicodeWide;
assert_eq!(str_width_with("\u{09CD}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{09CD}\u{0930}", u), 1);
assert_eq!(str_width_with("\u{09CD}\u{200D}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{0915}\u{09CD}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{0915}\u{09CD}\u{0930}", u), 1);
assert_eq!(str_width_with("\u{0995}\u{09CD}\u{0930}", uw), 1);
assert_eq!(str_width_with("\u{09CD}\u{0915}", uw), 2);
assert_eq!(str_width_with("\u{0600}\u{0930}", uw), 2);
assert_eq!(str_width_with("\u{0915}\u{09CD}\u{0924}", u), 1);
assert_eq!(str_width_with("\u{0915}\u{09CD}\u{0930}\u{094D}\u{0924}", uw), 2);
assert_eq!(str_width_with("\u{0915}\u{09CD}\u{0930}\u{094D}\u{0924}", u), 2);
// All 23 class-6 and class-18 linkers in std/unicode.blood (Unicode 18.0.0).
assert_eq!(&*rt::text::unicode_version(), "18.0.0");
for &cp in [0x094Du32, 0x09CDu32, 0x0ACDu32, 0x0B4Du32, 0x0C4Du32, 0x0D4Du32, 0x1039u32, 0x17D2u32, 0x1A60u32, 0x1B44u32, 0x1BABu32, 0x1CF5u32, 0x1CF6u32, 0xA9C0u32, 0xAAF6u32, 0x10A3Fu32, 0x11133u32, 0x113D0u32, 0x1193Eu32, 0x11A3Au32, 0x11A47u32, 0x11A99u32, 0x11F42u32].iter() {
let pair: Str = rt::str_concat(&rt::text::from_scalar(cp), "\u{0930}");
assert_eq!(rt::text::cluster_bounded(&pair, 0, pair.len() as u64).end, pair.len() as u64);
assert_eq!(str_width_with(&pair, uw), 1);
assert_eq!(str_width_with(&pair, u), 1);
}
Ok(())
});
}

#[test]
fn printable_ascii_shortcuts_in_cluster_width_with_and_wrap_break_preserve_unicode_boundaries() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
for b in 32u8..127 {
let ch: Str = rt::text::from_scalar(b as u32);
for &m in [u, wc, nz, uw].iter() {
assert_eq!(cluster_width_with(&ch, 0, 1, m), 1);
assert_eq!(cluster_width_with(&ch, 0, 99, m), 1);
}
}
for &ctrl in ["\u{0000}", "\t", "\n", "\r", "\u{001F}", "\u{007F}"].iter() {
for &m in [u, wc, nz, uw].iter() {
assert_eq!(cluster_width_with(ctrl, 0, 1, m), 0);
}
}
assert_eq!(cluster_width_with("e\u{0301}", 0, 3, u), 1);
assert_eq!(cluster_width_with("#\u{FE0F}", 0, 4, u), 2);
assert_eq!(cluster_width_with("#\u{FE0F}", 0, 1, u), 1);
assert_eq!(cluster_width_with(" \u{FE0F}", 0, 4, u), 2);
assert_eq!(cluster_width_with("1\u{FE0F}\u{20E3}", 0, 7, u), 2);
assert!(wrap_break("hello world", 0, 11, 5) == (LineBreak { end: 5, next: 6, cols: 5 }));
assert!(wrap_break("hello world", 0, 11, 7) == (LineBreak { end: 5, next: 6, cols: 5 }));
// ASCII space followed by non-joining CJK remains a breakable standalone space.
assert!(wrap_break("a 日", 0, 5, 3) == (LineBreak { end: 1, next: 2, cols: 1 }));
assert!(wrap_break("a 日", 0, 5, 4) == (LineBreak { end: 5, next: 5, cols: 4 }));
assert!(wrap_break("a\u{65E5}b", 0, 5, 1) == (LineBreak { end: 1, next: 1, cols: 1 }));
assert!(wrap_break("a\u{65E5}b", 0, 5, 3) == (LineBreak { end: 4, next: 4, cols: 3 }));
assert!(wrap_break("a\tb", 0, 3, 2) == (LineBreak { end: 3, next: 3, cols: 2 }));
Ok(())
});
}

#[test]
fn next_wrapped_line_with_max_cols_zero_handles_empty_no_newline_trailing_newline_past_end_and_long_lines() {
rt::testing::check(|| {
let mut at_empty: u64 = 0;
assert!(next_wrapped_line("", 0, &mut at_empty) == (TextLine { start: 0, end: 0, cols: 0 }) && at_empty == 1);
assert!(next_wrapped_line("", 0, &mut at_empty) == (TextLine { start: 0, end: 0, cols: 0 }) && at_empty == 1);
let mut at_plain: u64 = 0;
assert!(next_wrapped_line("hello", 0, &mut at_plain) == (TextLine { start: 0, end: 5, cols: 5 }) && at_plain == 6);
let mut at_trail: u64 = 0;
assert!(next_wrapped_line("a\n", 0, &mut at_trail) == (TextLine { start: 0, end: 1, cols: 1 }) && at_trail == 2);
assert!(next_wrapped_line("a\n", 0, &mut at_trail) == (TextLine { start: 2, end: 2, cols: 0 }) && at_trail == 3);
let mut long: Str = Str::with_capacity(100);
for _i in 0u64..80 {
long.push_str("a");
}
long.push_str("\nb");
let mut at_long: u64 = 0;
assert!(next_wrapped_line(&long, 0, &mut at_long) == (TextLine { start: 0, end: 80, cols: 80 }) && at_long == 81);
assert!(next_wrapped_line(&long, 0, &mut at_long) == (TextLine { start: 81, end: 82, cols: 1 }) && at_long == 83);
let mut long_no_nl: Str = Str::with_capacity(80);
for _i in 0u64..80 {
long_no_nl.push_str("z");
}
let mut at_nn: u64 = 0;
assert!(next_wrapped_line(&long_no_nl, 0, &mut at_nn) == (TextLine { start: 0, end: 80, cols: 80 }) && at_nn == 81);
Ok(())
});
}

/// Whether a truncated `fit_with` output keeps `…` as its own standalone 3-byte grapheme cluster
/// starting at `t.head` (neither merged into a preceding cluster nor extended by a following one).
pub(crate) fn has_separate_ellipsis(out: &str, t: Trim) -> bool {
if !t.dots {
return true;
}
if !rt::text::matches_at(out, t.head, "…") {
return false;
}
if rt::text::cluster_bounded(out, t.head, out.len() as u64).end != t.head + 3 {
return false;
}
let mut pos: u64 = 0;
while pos < t.head {
let next: u64 = rt::text::cluster_bounded(out, pos, out.len() as u64).end;
if next <= pos {
return false;
}
pos = next;
}
pos == t.head
}

/// Checks width parity with `trim_with` and standalone-ellipsis clustering for `fit_with`.
pub(crate) fn fit_matches_trim(s: &str, cols: u64, cut: Cut, m: WidthMethod) -> bool {
let t: Trim = trim_with(s, 0, s.len() as u64, cols, cut, m);
let out: Str = fit_with(s, cols, cut, m);
let head_w: u64 = str_width_range_with(s, 0, t.head, m, 0);
let tail_w: u64 = str_width_range_with(s, t.tail, s.len() as u64, m, 0);
let dots_w: u64 = if t.dots {
1
} else {
0
};
str_width_with(&out, m) == head_w + dots_w + tail_w && has_separate_ellipsis(&out, t)
}

#[test]
fn right_and_middle_cuts_drop_trailing_prepend_clusters_that_would_join_the_ellipsis() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
assert_eq!(&*fit("\u{0600}\u{00AD}x", 2, Cut::Right), "…");
assert!(trim("\u{0600}\u{00AD}x", 0, 5, 2, Cut::Right) == (Trim { head: 0, tail: 5, dots: true }));
assert_eq!(&*fit("\u{0600}\u{00AD}xx", 2, Cut::Right), "…");
assert_eq!(&*fit("\u{0600}\u{00AD}xy", 3, Cut::Middle), "…y");
assert!(trim("\u{0600}\u{00AD}xy", 0, 6, 3, Cut::Middle) == (Trim { head: 0, tail: 5, dots: true }));
assert_eq!(&*fit("\u{0600}\u{0601}\u{00AD}xx", 2, Cut::Right), "…");
assert_eq!(&*fit("\u{0600}\u{0601}\u{00AD}xx", 3, Cut::Right), "\u{0600}\u{0601}\u{00AD}…");
assert_eq!(&*fit("\u{0600}a", 2, Cut::Right), "\u{0600}a");
assert_eq!(&*fit("\u{0600}abc", 2, Cut::Right), "\u{0600}a…");
assert_eq!(&*fit("a\u{0600}\u{00AD}x", 3, Cut::Right), "a…");
assert_eq!(&*fit("a \u{0600}\u{00AD}x", 4, Cut::Right), "a…");
assert_eq!(&*fit("\u{0600}\u{00AD}xx", 3, Cut::Right), "\u{0600}\u{00AD}…");
assert_eq!(&*fit("\u{0600}\u{200B}xy", 2, Cut::Right), "\u{0600}\u{200B}…");
assert_eq!(&*fit("\u{0600}\u{0301}\u{00AD}xx", 2, Cut::Right), "\u{0600}\u{0301}…");
assert_eq!(&*fit("\u{110BD}\u{00AD}x", 2, Cut::Right), "…");
assert_eq!(&*fit("a\u{0600}\u{00AD}\u{00AD}\u{0301}bc", 5, Cut::Middle), "a…bc");
for &m in [u, wc, nz, uw].iter() {
assert!(fit_matches_trim("\u{0600}\u{00AD}x", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{00AD}xx", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{00AD}xy", 3, Cut::Middle, m));
assert!(fit_matches_trim("\u{0600}\u{0601}\u{00AD}xx", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{0601}\u{00AD}xx", 3, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}a", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}abc", 2, Cut::Right, m));
assert!(fit_matches_trim("a\u{0600}\u{00AD}x", 3, Cut::Right, m));
assert!(fit_matches_trim("a \u{0600}\u{00AD}x", 4, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{00AD}xx", 3, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{200B}xy", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{0600}\u{0301}\u{00AD}xx", 2, Cut::Right, m));
assert!(fit_matches_trim("\u{110BD}\u{00AD}x", 2, Cut::Right, m));
assert!(fit_matches_trim("a\u{0600}\u{00AD}\u{00AD}\u{0301}bc", 5, Cut::Middle, m));
}
assert_eq!(&*fit_with("\u{0600}\u{0601}\u{00AD}xx", 3, Cut::Right, wc), "…");
assert_eq!(&*fit_with("\u{0600}\u{0601}\u{00AD}xx", 3, Cut::Right, uw), "…");
assert_eq!(&*fit_with("\u{0600}a", 2, Cut::Right, wc), "\u{0600}a");
assert_eq!(&*fit_with("\u{0600}a", 2, Cut::Right, uw), "\u{0600}a");
Ok(())
});
}

pub(crate) fn za_scalar_width(c: u32) -> u64 {
let _budget = AllocBudget::new(0);
scalar_width(c)
}

pub(crate) fn za_cluster_width_with(s: &str, at: u64, end: u64, method: WidthMethod) -> u64 {
let _budget = AllocBudget::new(0);
cluster_width_with(s, at, end, method)
}

pub(crate) fn za_str_width_range_with(s: &str, from: u64, to: u64, method: WidthMethod, tab_width: u64) -> u64 {
let _budget = AllocBudget::new(0);
str_width_range_with(s, from, to, method, tab_width)
}

pub(crate) fn za_str_width_with(s: &str, method: WidthMethod) -> u64 {
let _budget = AllocBudget::new(0);
str_width_with(s, method)
}

pub(crate) fn za_wrap_break_with(s: &str, start: u64, limit: u64, max_cols: u64, method: WidthMethod) -> LineBreak {
let _budget = AllocBudget::new(0);
wrap_break_with(s, start, limit, max_cols, method)
}

pub(crate) fn za_next_wrapped_line(text: &str, max_cols: u64, at: &mut u64) -> TextLine {
let _budget = AllocBudget::new(0);
next_wrapped_line(text, max_cols, at)
}

pub(crate) fn za_next_wrapped_line_with(text: &str, max_cols: u64, at: &mut u64, method: WidthMethod) -> TextLine {
let _budget = AllocBudget::new(0);
next_wrapped_line_with(text, max_cols, at, method)
}

pub(crate) fn za_trim_with(s: &str, from: u64, to: u64, cols: u64, cut: Cut, method: WidthMethod) -> Trim {
let _budget = AllocBudget::new(0);
trim_with(s, from, to, cols, cut, method)
}

#[test]
fn measurement_wrapping_and_trimming_stay_zero_heap_alloc_across_scripts() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
assert_eq!(za_scalar_width(0x61), 1);
assert_eq!(za_scalar_width(0x00), 0);
assert_eq!(za_scalar_width(0x1F), 0);
assert_eq!(za_scalar_width(0x7F), 0);
assert_eq!(za_scalar_width(0x200D), 0);
assert_eq!(za_scalar_width(0x1F1FA), 1);
assert_eq!(za_scalar_width(0xFE0F), 0);
assert_eq!(za_scalar_width(0x0915), 1);
assert_eq!(za_scalar_width(0x094D), 0);
assert_eq!(za_scalar_width(0x0600), 1);
assert_eq!(za_scalar_width(0x110BD), 1);
assert_eq!(za_scalar_width(0x6F22), 2);
assert_eq!(za_scalar_width(0x1160), 0);
let ascii: Str = Str::lit("hello world");
let long_ascii: Str = Str::lit("abcdefghijklmnopqrstuvwxyz 0123456789");
let c0: Str = Str::lit("\u{0000}\u{0007}\u{001F}\u{007F}");
let zwj: Str = Str::lit("\u{1F469}\u{200D}\u{1F680}");
let ri: Str = Str::lit("\u{1F1FA}\u{1F1F8}");
let vs16: Str = Str::lit("#\u{FE0F}");
let dev: Str = Str::lit("\u{0915}\u{094D}\u{0924}");
let prep: Str = Str::lit("\u{0600}\u{00AD}x");
let prep_mid: Str = Str::lit("\u{0600}\u{00AD}xy");
let prep4: Str = Str::lit("\u{110BD}\u{00AD}x");
let vs16_cut: Str = Str::lit("x\u{00AD}\u{FE0F}y");
assert_eq!(za_cluster_width_with(&ascii, 0, 1, u), 1);
assert_eq!(za_cluster_width_with(&c0, 0, 1, u), 0);
assert_eq!(za_cluster_width_with(&zwj, 0, zwj.len() as u64, u), 2);
assert_eq!(za_cluster_width_with(&zwj, 0, zwj.len() as u64, wc), 4);
assert_eq!(za_cluster_width_with(&zwj, 0, zwj.len() as u64, nz), 4);
assert_eq!(za_cluster_width_with(&zwj, 0, zwj.len() as u64, uw), 2);
assert_eq!(za_cluster_width_with(&ri, 0, ri.len() as u64, u), 2);
assert_eq!(za_cluster_width_with(&vs16, 0, vs16.len() as u64, u), 2);
assert_eq!(za_cluster_width_with(&vs16, 0, vs16.len() as u64, wc), 1);
assert_eq!(za_cluster_width_with(&dev, 0, dev.len() as u64, u), 2);
assert_eq!(za_cluster_width_with(&prep, 0, 2, u), 1);
assert_eq!(za_cluster_width_with(&prep4, 0, 4, u), 1);
assert_eq!(za_str_width_with(&ascii, u), 11);
assert_eq!(za_str_width_with(&long_ascii, u), 37);
assert_eq!(za_str_width_with(&c0, u), 0);
assert_eq!(za_str_width_with(&zwj, u), 2);
assert_eq!(za_str_width_with(&ri, u), 2);
assert_eq!(za_str_width_with(&vs16, u), 2);
assert_eq!(za_str_width_with(&dev, u), 2);
assert_eq!(za_str_width_with(&prep, u), 3);
assert_eq!(za_str_width_with(&prep4, u), 3);
assert_eq!(za_str_width_range_with("a\tb\tc", 0, 5, u, 4), 11);
assert!(za_wrap_break_with(&ascii, 0, ascii.len() as u64, 5, u) == (LineBreak { end: 5, next: 6, cols: 5 }));
assert!(za_wrap_break_with(&long_ascii, 0, long_ascii.len() as u64, 26, u) == (LineBreak { end: 26, next: 27, cols: 26 }));
for &m in [u, wc, nz, uw].iter() {
for &s in ["hello world", "abcdefghijklmnopqrstuvwxyz 0123456789", "\u{0000}\u{0007}\u{001F}\u{007F}", "\u{1F469}\u{200D}\u{1F680}", "\u{1F1FA}\u{1F1F8}", "\u{1F1FA}\u{0301}", "\u{1F1FA}\u{FE0E}", "\u{1F1FA}\u{200D}", "#\u{FE0F}", "\u{0915}\u{094D}\u{0924}", "\u{0600}\u{00AD}x", "\u{110BD}\u{00AD}x"].iter() {
let n: u64 = s.len() as u64;
let c_end: u64 = rt::text::cluster_bounded(s, 0, n).end;
let cw: u64 = za_cluster_width_with(s, 0, c_end, m);
let rw: u64 = za_str_width_range_with(s, 0, n, m, 4);
let sw: u64 = za_str_width_with(s, m);
let br: LineBreak = za_wrap_break_with(s, 0, n, 4, m);
assert_eq!(cw, cluster_width_with(s, 0, c_end, m));
assert_eq!(rw, sw);
assert!(br.end <= br.next && br.next <= n);
}
}
let para: Str = Str::lit("ab cd\nef");
let mut at: u64 = 0;
assert!(za_next_wrapped_line(&para, 3, &mut at) == (TextLine { start: 0, end: 2, cols: 2 }) && at == 3);
assert!(za_next_wrapped_line(&para, 3, &mut at) == (TextLine { start: 3, end: 5, cols: 2 }) && at == 6);
assert!(za_next_wrapped_line(&para, 3, &mut at) == (TextLine { start: 6, end: 8, cols: 2 }) && at == 9);
let mut at0: u64 = 0;
assert!(za_next_wrapped_line(&para, 0, &mut at0) == (TextLine { start: 0, end: 5, cols: 5 }) && at0 == 6);
assert!(za_wrap_break_with("    hello", 0, 9, 8, u) == (LineBreak { end: 4, next: 4, cols: 4 }));
let mut at_zwj: u64 = 0;
assert!(za_next_wrapped_line_with(&zwj, 3, &mut at_zwj, wc) == (TextLine { start: 0, end: zwj.len() as u64, cols: 4 }) && at_zwj == zwj.len() as u64 + 1);
// `trim_with` uses at most 7-byte SSO probes and allocates nothing; `fit_with` calls
// `std.text.with_capacity` to build an owned output string and is intentionally excluded here.
assert!(za_trim_with(&prep, 0, prep.len() as u64, 2, Cut::Right, u) == (Trim { head: 0, tail: 5, dots: true }));
assert!(za_trim_with(&prep_mid, 0, prep_mid.len() as u64, 3, Cut::Middle, u) == (Trim { head: 0, tail: 5, dots: true }));
assert!(za_trim_with(&prep4, 0, prep4.len() as u64, 2, Cut::Right, u) == (Trim { head: 0, tail: 7, dots: true }));
assert!(za_trim_with(&vs16_cut, 0, vs16_cut.len() as u64, 2, Cut::Left, u) == (Trim { head: 0, tail: 6, dots: true }));
let plain_w1: Str = Str::lit("──────────────────────────────── • · — ✓ ⠿");
assert_eq!(za_str_width_with(&plain_w1, u), 42);
assert!(za_trim_with(&plain_w1, 0, plain_w1.len() as u64, 35, Cut::Right, u).dots);
assert!(za_trim_with(&long_ascii, 0, long_ascii.len() as u64, 35, Cut::Right, u) == (Trim { head: 34, tail: 37, dots: true }));
assert!(za_trim_with(&long_ascii, 0, long_ascii.len() as u64, 35, Cut::Left, u) == (Trim { head: 0, tail: 3, dots: true }));
assert!(za_wrap_break_with("• item · tail", 0, 16, 6, u) == (LineBreak { end: 8, next: 9, cols: 6 }));
Ok(())
});
}

#[test]
fn wrap_break_breaks_after_leading_spaces_only_when_the_following_word_fits_alone() {
rt::testing::check(|| {
assert!(wrap_break("    hello", 0, 9, 8) == (LineBreak { end: 4, next: 4, cols: 4 }));
assert!(wrap_break("    hello", 4, 9, 8) == (LineBreak { end: 9, next: 9, cols: 5 }));
assert!(wrap_break("    hello world", 0, 15, 8) == (LineBreak { end: 4, next: 4, cols: 4 }));
assert!(wrap_break("    hello world", 4, 15, 8) == (LineBreak { end: 9, next: 10, cols: 5 }));
assert!(wrap_break("    hello world", 10, 15, 8) == (LineBreak { end: 15, next: 15, cols: 5 }));
assert!(wrap_break("    verylongword", 0, 16, 8) == (LineBreak { end: 8, next: 8, cols: 8 }));
assert!(wrap_break("    verylongword", 8, 16, 8) == (LineBreak { end: 16, next: 16, cols: 8 }));
assert!(wrap_break("    hi", 0, 6, 8) == (LineBreak { end: 6, next: 6, cols: 6 }));
assert!(wrap_break("    12345678", 0, 12, 8) == (LineBreak { end: 4, next: 4, cols: 4 }));
assert!(wrap_break("    12345678", 4, 12, 8) == (LineBreak { end: 12, next: 12, cols: 8 }));
assert!(wrap_break("    a bcde", 0, 10, 8) == (LineBreak { end: 5, next: 6, cols: 5 }));
assert!(wrap_break("    a bcde", 6, 10, 8) == (LineBreak { end: 10, next: 10, cols: 4 }));
let comb: Str = Str::lit("  e\u{0301}e\u{0301}e\u{0301}");
assert_eq!(comb.len() as u64, 11);
assert!(wrap_break(&comb, 0, comb.len() as u64, 3) == (LineBreak { end: 2, next: 2, cols: 2 }));
assert!(wrap_break(&comb, 2, comb.len() as u64, 3) == (LineBreak { end: 11, next: 11, cols: 3 }));
assert!(wrap_break("  \u{65E5}", 0, 5, 2) == (LineBreak { end: 2, next: 2, cols: 2 }));
assert!(wrap_break("  \u{65E5}", 2, 5, 2) == (LineBreak { end: 5, next: 5, cols: 2 }));
Ok(())
});
}

#[test]
fn next_wrapped_line_with_measures_and_wraps_according_to_widthmethod() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let couple: Str = Str::lit("\u{1F468}\u{200D}\u{1F469}");
assert_eq!(couple.len() as u64, 11);
let mut at_wc3: u64 = 0;
assert!(next_wrapped_line_with(&couple, 3, &mut at_wc3, wc) == (TextLine { start: 0, end: 11, cols: 4 }) && at_wc3 == 12);
let mut at_u3: u64 = 0;
assert!(next_wrapped_line_with(&couple, 3, &mut at_u3, u) == (TextLine { start: 0, end: 11, cols: 2 }) && at_u3 == 12);
let mut at_wc0: u64 = 0;
assert!(next_wrapped_line_with(&couple, 0, &mut at_wc0, wc) == (TextLine { start: 0, end: 11, cols: 4 }) && at_wc0 == 12);
let mut at_u0: u64 = 0;
assert!(next_wrapped_line_with(&couple, 0, &mut at_u0, u) == (TextLine { start: 0, end: 11, cols: 2 }) && at_u0 == 12);
let with_a: Str = Str::lit("\u{1F468}\u{200D}\u{1F469} a");
let mut at_au3: u64 = 0;
assert!(next_wrapped_line_with(&with_a, 3, &mut at_au3, u) == (TextLine { start: 0, end: 11, cols: 2 }) && at_au3 == 12);
assert!(next_wrapped_line_with(&with_a, 3, &mut at_au3, u) == (TextLine { start: 12, end: 13, cols: 1 }) && at_au3 == 14);
let mut at_awc3: u64 = 0;
assert!(next_wrapped_line_with(&with_a, 3, &mut at_awc3, wc) == (TextLine { start: 0, end: 11, cols: 4 }) && at_awc3 == 12);
assert!(next_wrapped_line_with(&with_a, 3, &mut at_awc3, wc) == (TextLine { start: 12, end: 13, cols: 1 }) && at_awc3 == 14);
let mut at_au4: u64 = 0;
assert!(next_wrapped_line_with(&with_a, 4, &mut at_au4, u) == (TextLine { start: 0, end: 13, cols: 4 }) && at_au4 == 14);
let mut at_awc4: u64 = 0;
assert!(next_wrapped_line_with(&with_a, 4, &mut at_awc4, wc) == (TextLine { start: 0, end: 11, cols: 4 }) && at_awc4 == 12);
assert!(next_wrapped_line_with(&with_a, 4, &mut at_awc4, wc) == (TextLine { start: 12, end: 13, cols: 1 }) && at_awc4 == 14);
let indented_couple: Str = Str::lit("  \u{1F468}\u{200D}\u{1F469}");
let mut at_iu4: u64 = 0;
assert!(next_wrapped_line_with(&indented_couple, 4, &mut at_iu4, u) == (TextLine { start: 0, end: 13, cols: 4 }) && at_iu4 == 14);
let mut at_iwc4: u64 = 0;
assert!(next_wrapped_line_with(&indented_couple, 4, &mut at_iwc4, wc) == (TextLine { start: 0, end: 2, cols: 2 }) && at_iwc4 == 2);
assert!(next_wrapped_line_with(&indented_couple, 4, &mut at_iwc4, wc) == (TextLine { start: 2, end: 13, cols: 4 }) && at_iwc4 == 14);
let para: Str = Str::lit("    hello\nworld");
let mut at_p: u64 = 0;
assert!(next_wrapped_line_with(&para, 8, &mut at_p, u) == (TextLine { start: 0, end: 4, cols: 4 }) && at_p == 4);
assert!(next_wrapped_line_with(&para, 8, &mut at_p, u) == (TextLine { start: 4, end: 9, cols: 5 }) && at_p == 10);
assert!(next_wrapped_line_with(&para, 8, &mut at_p, u) == (TextLine { start: 10, end: 15, cols: 5 }) && at_p == 16);
Ok(())
});
}

pub(crate) fn repeat_str(n: u64, ch: &str) -> Str {
let mut out: Str = Str::with_capacity((n * ch.len() as u64) as usize);
for _i in 0u64..n {
out.push_str(ch);
}
out
}

pub(crate) fn oracle_width_range(s: &str, from: u64, to: u64, method: WidthMethod) -> u64 {
let lim: u64 = if to > s.len() as u64 {
s.len() as u64
} else {
to
};
let mut i: u64 = from;
let mut total: u64 = 0;
while i < lim {
let cl_end: u64 = rt::text::cluster_bounded(s, i, lim).end;
if cl_end <= i {
break;
}
total = total.saturating_add(cluster_width_with(s, i, cl_end, method));
i = cl_end;
}
total
}

#[test]
fn plain_w1_and_simd_ascii_run_boundaries_preserve_width_wrapping_and_truncation() {
rt::testing::check(|| {
let u = WidthMethod::Unicode;
let wc = WidthMethod::Wcwidth;
let nz = WidthMethod::NoZwj;
let uw = WidthMethod::UnicodeWide;
let methods: [WidthMethod; 4] = [wc, u, nz, uw];
// SIMD 32-byte chunk boundaries: 31, 32, 33, 63, 64, 65.
for &len in [31u64, 32u64, 33u64, 63u64, 64u64, 65u64].iter() {
let base: Str = repeat_str(len, "a");
let with_comb: Str = rt::str_concat(&base, "\u{0301}");
let with_box: Str = rt::str_concat(&base, "─");
let with_dot: Str = rt::str_concat(&base, "·");
let with_box_comb: Str = rt::str_concat(&base, "─\u{0301}");
let with_box_vs16: Str = rt::str_concat(&base, "─\u{fe0f}");
let with_hash_vs16: Str = rt::str_concat(&base, "#\u{fe0f}");
let with_tab: Str = rt::str_concat(&base, "\tx");
let with_del: Str = rt::str_concat(&base, "\u{007f}x");
let with_nul: Str = rt::str_concat(&base, "\u{0000}x");
let with_sp_box: Str = rt::str_concat(&base, "   •");
let with_sp_comb: Str = rt::str_concat(&base, "   \u{0301}");
for &m in methods.iter() {
let vs16_w: u64 = if matches!(m, WidthMethod::Wcwidth) {
1
} else {
2
};
assert_eq!(str_width_with(&base, m), len);
assert_eq!(str_width_range_with(&base, 1, len, m, 0), len - 1);
assert_eq!(str_width_with(&with_comb, m), len);
assert_eq!(str_width_with(&with_box, m), len + 1);
assert_eq!(str_width_with(&with_dot, m), len + 1);
assert_eq!(str_width_with(&with_box_comb, m), len + 1);
assert_eq!(str_width_with(&with_box_vs16, m), len + vs16_w);
assert_eq!(str_width_with(&with_hash_vs16, m), len + vs16_w);
assert_eq!(str_width_range_with(&with_tab, 0, with_tab.len() as u64, m, 4), len + 5);
assert_eq!(str_width_with(&with_tab, m), len + 1);
assert_eq!(str_width_with(&with_del, m), len + 1);
assert_eq!(str_width_with(&with_nul, m), len + 1);
// Truncated UTF-8 boundary right after a SIMD ASCII run matches the cluster oracle.
assert_eq!(str_width_range_with(&with_box, 0, len + 1, m, 0), oracle_width_range(&with_box, 0, len + 1, m));
assert_eq!(str_width_range_with(&with_box, 0, len + 2, m, 0), oracle_width_range(&with_box, 0, len + 2, m));
assert_eq!(str_width_range_with(&with_dot, 0, len + 1, m, 0), oracle_width_range(&with_dot, 0, len + 1, m));
// Cut.Right with combining mark / VS16 / plain_w1 right at the column boundary.
assert!(trim_with(&with_comb, 0, with_comb.len() as u64, len, Cut::Right, m) == (Trim { head: len + 2, tail: len + 2, dots: false }));
assert!(trim_with(&with_comb, 0, with_comb.len() as u64, len - 1, Cut::Right, m) == (Trim { head: len - 2, tail: len + 2, dots: true }));
assert!(trim_with(&with_box, 0, with_box.len() as u64, len + 1, Cut::Right, m) == (Trim { head: len + 3, tail: len + 3, dots: false }));
assert!(trim_with(&with_box, 0, with_box.len() as u64, len, Cut::Right, m) == (Trim { head: len - 1, tail: len + 3, dots: true }));
if matches!(m, WidthMethod::Wcwidth) {
assert!(trim_with(&with_hash_vs16, 0, with_hash_vs16.len() as u64, len + 1, Cut::Right, m) == (Trim { head: len + 4, tail: len + 4, dots: false }));
assert!(trim_with(&with_box_vs16, 0, with_box_vs16.len() as u64, len + 1, Cut::Right, m) == (Trim { head: len + 6, tail: len + 6, dots: false }));
} else {
assert!(trim_with(&with_hash_vs16, 0, with_hash_vs16.len() as u64, len + 1, Cut::Right, m) == (Trim { head: len, tail: len + 4, dots: true }));
assert!(trim_with(&with_box_vs16, 0, with_box_vs16.len() as u64, len + 1, Cut::Right, m) == (Trim { head: len, tail: len + 6, dots: true }));
}
// Trailing spaces before plain_w1 drop on cut; space + combining mark stays atomic.
assert!(trim_with(&with_sp_box, 0, with_sp_box.len() as u64, len + 3, Cut::Right, m) == (Trim { head: len, tail: with_sp_box.len() as u64, dots: true }));
assert!(trim_with(&with_sp_comb, 0, with_sp_comb.len() as u64, len + 3, Cut::Right, m) == (Trim { head: with_sp_comb.len() as u64, tail: with_sp_comb.len() as u64, dots: false }));
assert!(trim_with(&with_sp_comb, 0, with_sp_comb.len() as u64, len + 2, Cut::Right, m) == (Trim { head: len, tail: with_sp_comb.len() as u64, dots: true }));
}
}
// Representative TUI plain_w1 scalars across all 4 WidthMethods and Cut modes.
for &m in methods.iter() {
assert!(trim_with("abc   •", 0, 9, 6, Cut::Right, m) == (Trim { head: 3, tail: 9, dots: true }));
assert!(trim_with("abc   •", 0, 9, 7, Cut::Right, m) == (Trim { head: 9, tail: 9, dots: false }));
assert!(trim_with("•", 0, 3, 1, Cut::Right, m) == (Trim { head: 3, tail: 3, dots: false }));
assert!(trim_with("•x", 0, 4, 1, Cut::Right, m) == (Trim { head: 0, tail: 4, dots: true }));
assert!(trim_with("abc\t", 0, 4, 3, Cut::Right, m) == (Trim { head: 4, tail: 4, dots: false }));
assert!(trim_with("─────", 0, 15, 3, Cut::Right, m) == (Trim { head: 6, tail: 15, dots: true }));
assert!(trim_with("─────", 0, 15, 3, Cut::Left, m) == (Trim { head: 0, tail: 9, dots: true }));
assert!(trim_with("─────", 0, 15, 3, Cut::Middle, m) == (Trim { head: 3, tail: 12, dots: true }));
assert_eq!(&*fit_with("foo · bar · baz", 7, Cut::Left, m), "…· baz");
assert_eq!(&*fit_with("foo · bar · baz", 7, Cut::Middle, m), "foo…baz");
assert!(wrap_break_with("• item", 0, 8, 4, m) == (LineBreak { end: 3, next: 4, cols: 1 }));
assert!(wrap_break_with("• item", 0, 8, 6, m) == (LineBreak { end: 8, next: 8, cols: 6 }));
assert!(wrap_break_with("  • item", 0, 10, 2, m) == (LineBreak { end: 2, next: 2, cols: 2 }));
assert!(wrap_break_with("    ────", 0, 16, 6, m) == (LineBreak { end: 4, next: 4, cols: 4 }));
assert!(wrap_break_with("a · b", 0, 6, 3, m) == (LineBreak { end: 4, next: 5, cols: 3 }));
assert!(wrap_break_with("a · b", 0, 6, 2, m) == (LineBreak { end: 1, next: 2, cols: 1 }));
assert!(wrap_break_with("┃ text", 0, 8, 4, m) == (LineBreak { end: 3, next: 4, cols: 1 }));
assert!(wrap_break_with("a\u{0301} •", 0, 7, 2, m) == (LineBreak { end: 3, next: 4, cols: 1 }));
assert!(wrap_break_with("a •\u{0301}", 0, 7, 2, m) == (LineBreak { end: 1, next: 2, cols: 1 }));
for &sample in ["a·b", "·", "a─b", "─", "a•b", "a✓b", "a⠿b", "a…b", "a⋯b"].iter() {
for cut in 0u64..sample.len() as u64 {
assert_eq!(str_width_range_with(sample, 0, cut, m, 0), oracle_width_range(sample, 0, cut, m));
}
}
assert_eq!(str_width_with("–—‘’“”•…‹›⋯✓✗⠀⠿⣿─│┃▀█·éΩЯ", m), 25);
}
Ok(())
});
}

#[test]
fn str_width_range_with_saturates_at_std_u64_max_across_simd_ascii_runs_and_plain_w1() {
rt::testing::check(|| {
let run40: Str = repeat_str(40, "a");
let s1: Str = rt::str_concat("\t", &rt::str_concat(&run40, "─\t"));
let s2: Str = rt::str_concat("\t", &run40);
let methods: [WidthMethod; 4] = [WidthMethod::Wcwidth, WidthMethod::Unicode, WidthMethod::NoZwj, WidthMethod::UnicodeWide];
for &m in methods.iter() {
assert_eq!(str_width_range_with(&s1, 0, s1.len() as u64, m, u64::MAX), u64::MAX);
assert_eq!(str_width_range_with(&s2, 0, s2.len() as u64, m, u64::MAX - 10), u64::MAX);
assert_eq!(str_width_range_with("\t─", 0, 4, m, u64::MAX), u64::MAX);
assert_eq!(str_width_range_with("\t──", 0, 7, m, u64::MAX - 1), u64::MAX);
assert_eq!(str_width_range_with("\t─", 0, 4, m, u64::MAX - 2), u64::MAX - 1);
}
Ok(())
});
}

#[test]
fn is_hidden_or_control_flags_control_separator_bidi_and_invisible_format_scalars_without_rejecting_out_of_range_values() {
rt::testing::check(|| {
let flagged: [u32; 28] = [0x00, 0x09, 0x0A, 0x1F, 0x7F, 0x80, 0x85, 0x9F, 0x00AD, 0x061C, 0x180E, 0x200B, 0x200C, 0x200D, 0x200E, 0x200F, 0x2028, 0x2029, 0x202A, 0x202E, 0x2060, 0x2064, 0x2066, 0x2069, 0xFEFF, 0xFFF9, 0xFFFB, 0xE007F];
for &codepoint in flagged.iter() {
assert!(is_hidden_or_control(codepoint));
}
for codepoint in 0x206Au32..=0x206F {
assert!(is_hidden_or_control(codepoint));
}
assert!(is_hidden_or_control(0xE0000));
let allowed: [u32; 17] = [0x20, 0x41, 0x7E, 0xA0, 0x00E9, 0x200A, 0x2010, 0x2027, 0x202F, 0x205F, 0x2065, 0x2070, 0x4E2D, 0xFFF8, 0xFFFC, 0x1F680, 0xE0080];
for &codepoint in allowed.iter() {
assert!(!is_hidden_or_control(codepoint));
}
assert!(!is_hidden_or_control(0xD800));
assert!(!is_hidden_or_control(0xDFFF));
assert!(!is_hidden_or_control(0x11_0000));
Ok(())
});
}

pub(crate) fn exercise_bidi_class_zero_alloc() {
let _budget = AllocBudget::new(0);
let class_cases: [(u32, u8); 60] = [(0x41, BIDI_L), (0x35, BIDI_EN), (0x20, BIDI_WS), (0x2B, BIDI_ES), (0x24, BIDI_ET), (0x2C, BIDI_CS), (0x00, BIDI_BN), (0x21, BIDI_ON), (0x00A0, BIDI_CS), (0x00AD, BIDI_BN), (0x00A3, BIDI_ET), (0x00B0, BIDI_ET), (0x00B2, BIDI_EN), (0x00E9, BIDI_L), (0x00D7, BIDI_ON), (0x0301, BIDI_NSM), (0x05B0, BIDI_NSM), (0x05D0, BIDI_R), (0x0600, BIDI_AN), (0x0663, BIDI_AN), (0x06F2, BIDI_EN), (0x066A, BIDI_ET), (0x060C, BIDI_CS), (0x064E, BIDI_NSM), (0x0606, BIDI_ON), (0x0628, BIDI_AL), (0x0711, BIDI_NSM), (0x07F6, BIDI_ON), (0x0890, BIDI_AN), (0x0710, BIDI_AL), (0x07CA, BIDI_R), (0x180B, BIDI_NSM), (0x2003, BIDI_WS), (0x200B, BIDI_BN), (0x200E, BIDI_L), (0x200F, BIDI_R), (0x2066, BIDI_ON), (0x202F, BIDI_CS), (0x20AC, BIDI_ET), (0x207A, BIDI_ES), (0x2070, BIDI_EN), (0x2014, BIDI_ON), (0x2212, BIDI_ES), (0x3000, BIDI_WS), (0x20D0, BIDI_NSM), (0xFB1E, BIDI_NSM), (0xFB29, BIDI_ES), (0xFD3E, BIDI_ON), (0xFB2A, BIDI_R), (0xFB50, BIDI_AL), (0xFE70, BIDI_AL), (0xFEFF, BIDI_BN), (0xFE0F, BIDI_NSM), (0x10800, BIDI_R), (0x1EE00, BIDI_AL), (0x1F600, BIDI_ON), (0xFFFD, BIDI_ON), (0xE0001, BIDI_BN), (0xE0100, BIDI_NSM), (0x4E2D, BIDI_L)];
for &(codepoint, expected) in class_cases.iter() {
assert_eq!(bidi_class(codepoint), expected);
}
assert!(is_strong_class(BIDI_L));
assert!(is_strong_class(BIDI_R));
assert!(is_strong_class(BIDI_AL));
assert!(!is_strong_class(BIDI_EN));
assert!(!is_strong_class(BIDI_AN));
assert!(!is_strong_class(BIDI_ON));
assert!(!is_strong_class(BIDI_BN));
assert!(!is_strong_class(BIDI_NONE));
assert!(is_an_prepend(0x0600));
assert!(is_an_prepend(0x0605));
assert!(is_an_prepend(0x06DD));
assert!(is_an_prepend(0x0890));
assert!(is_an_prepend(0x0891));
assert!(is_an_prepend(0x08E2));
assert!(!is_an_prepend(0x05FF));
assert!(!is_an_prepend(0x0606));
assert!(!is_an_prepend(0x0660));
assert!(!is_an_prepend(0x0892));
assert!(!is_an_prepend(0x08E3));
let level_zero = BidiRun { start: 0, len: 2, level: 0 };
let level_one = BidiRun { start: 2, len: 3, level: 1 };
let level_two = BidiRun { start: 5, len: 1, level: 2 };
assert!(!level_zero.is_rtl());
assert!(level_one.is_rtl());
assert!(!level_two.is_rtl());
assert!(!bidi_is_isolate_formatter(0x2065));
assert!(bidi_is_isolate_formatter(0x2066));
assert!(bidi_is_isolate_formatter(0x2069));
assert!(!bidi_is_isolate_formatter(0x206A));
assert_eq!(bidi_pack_class(BIDI_L, false), BIDI_L);
assert_eq!(bidi_pack_class(BIDI_L | BIDI_ORIG_L1_RESET, false), BIDI_L);
assert_eq!(bidi_pack_class(BIDI_ON, true), (BIDI_ON | BIDI_ORIG_L1_RESET));
assert_eq!(bidi_pack_class(BIDI_WS, false), (BIDI_WS | BIDI_ORIG_L1_RESET));
assert_eq!(bidi_pack_class(BIDI_BN, false), (BIDI_BN | BIDI_ORIG_L1_RESET));
let empty_cluster = BidiCluster::new();
assert_eq!(empty_cluster.finish(), (BIDI_BN | BIDI_ORIG_L1_RESET));
let mut boundary_cluster = BidiCluster::new();
boundary_cluster.push(0x200B);
boundary_cluster.push(0xFEFF);
assert_eq!(boundary_cluster.finish(), (BIDI_BN | BIDI_ORIG_L1_RESET));
let mut mark_cluster = BidiCluster::new();
mark_cluster.push(0x0301);
assert_eq!(mark_cluster.finish(), BIDI_NSM);
let mut isolate_cluster = BidiCluster::new();
isolate_cluster.push(0x2066);
assert_eq!(isolate_cluster.finish(), (BIDI_ON | BIDI_ORIG_L1_RESET));
isolate_cluster.push(0x0301);
assert_eq!(isolate_cluster.finish(), BIDI_ON);
let mut space_cluster = BidiCluster::new();
space_cluster.push(0x20);
space_cluster.push(0x0301);
assert_eq!(space_cluster.finish(), BIDI_ON);
let mut separator_cluster = BidiCluster::new();
separator_cluster.push(0x2B);
separator_cluster.push(0x0301);
assert_eq!(separator_cluster.finish(), BIDI_ON);
let mut common_cluster = BidiCluster::new();
common_cluster.push(0x2C);
common_cluster.push(0x1F3FB);
assert_eq!(common_cluster.finish(), BIDI_ON);
// Chained AN Prepend scalars promote to a following strong class.
let mut prepend_cluster = BidiCluster::new();
prepend_cluster.push(0x0600);
prepend_cluster.push(0x0601);
prepend_cluster.push(0x0628);
prepend_cluster.push(0x064E);
assert_eq!(prepend_cluster.finish(), BIDI_AL);
// A non-Prepend AN digit ends promotion before a later strong scalar.
let mut digit_cluster = BidiCluster::new();
digit_cluster.push(0x0600);
digit_cluster.push(0x0660);
digit_cluster.push(0x41);
assert_eq!(digit_cluster.finish(), BIDI_AN);
let mut number_cluster = BidiCluster::new();
number_cluster.push(0x31);
number_cluster.push(0x41);
assert_eq!(number_cluster.finish(), BIDI_EN);
}

#[test]
fn bidi_classification_packing_and_cluster_reduction_perform_zero_heap_allocations() {
rt::testing::check(|| {
exercise_bidi_class_zero_alloc();
Ok(())
});
}

pub(crate) fn exercise_bidi_reorder_zero_alloc(levels: &mut Vec<u8>, runs: &mut Vec<BidiRun>, items: &mut Vec<u32>, parallel: &mut ParallelLevels<u32>) {
let _budget = AllocBudget::new(0);
// Empty level slices return the validated carried strong class without mutating storage.
assert_eq!(bidi_resolve_implicit_from(levels, false, BIDI_AL), BIDI_AL);
assert_eq!(bidi_resolve_implicit_from(levels, true, BIDI_ON), BIDI_R);
assert!(levels.is_empty());
// Resolving an empty line in place is a no-op.
bidi_resolve_implicit_in_place(levels, false);
assert!(levels.is_empty());
// LTR line covering W1, W4 (ES across BN), W5 (both directions), W6, W7, N1/N2, I1, and L1.
let ltr_input: [u8; 15] = [bidi_pack_class(BIDI_L, false), bidi_pack_class(BIDI_EN, false), bidi_pack_class(BIDI_ON, false), bidi_pack_class(BIDI_R, false), bidi_pack_class(BIDI_NSM, false), bidi_pack_class(BIDI_ET, false), bidi_pack_class(BIDI_EN, false), bidi_pack_class(BIDI_ES, false), bidi_pack_class(BIDI_BN, false), bidi_pack_class(BIDI_EN, false), bidi_pack_class(BIDI_ET, false), bidi_pack_class(BIDI_ES, false), bidi_pack_class(BIDI_R, false), bidi_pack_class(BIDI_WS, false), bidi_pack_class(BIDI_ON, true)];
for &packed in ltr_input.iter() {
levels.push(packed);
}
bidi_resolve_implicit_in_place(levels, false);
let ltr_expected: [u8; 15] = [0, 0, 0, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 0, 0];
assert_eq!(levels.len() as u64, ltr_expected.len() as u64);
for position in 0..ltr_expected.len() as u64 {
assert_eq!(levels[position as usize], ltr_expected[position as usize]);
}
// RTL in-place resolution sets sos/eos to R so a neutral between L and R resolves to R.
levels.clear();
levels.push(bidi_pack_class(BIDI_L, false));
levels.push(bidi_pack_class(BIDI_ON, false));
levels.push(bidi_pack_class(BIDI_R, false));
bidi_resolve_implicit_in_place(levels, true);
assert_eq!(levels[0], 2);
assert_eq!(levels[1], 1);
assert_eq!(levels[2], 1);
// RTL line carrying AL: W2 turns EN into AN, W4 joins AN CS AN, W3 maps AL to R, I2/L1 finish.
levels.clear();
let rtl_input: [u8; 9] = [bidi_pack_class(BIDI_EN, false), bidi_pack_class(BIDI_CS, false), bidi_pack_class(BIDI_EN, false), bidi_pack_class(BIDI_ET, false), bidi_pack_class(BIDI_AL, false), bidi_pack_class(BIDI_L, false), bidi_pack_class(BIDI_ON, false), bidi_pack_class(BIDI_L, false), bidi_pack_class(BIDI_WS, false)];
for &packed in rtl_input.iter() {
levels.push(packed);
}
assert_eq!(bidi_resolve_implicit_from(levels, true, BIDI_AL), BIDI_L);
let rtl_expected: [u8; 9] = [2, 2, 2, 1, 1, 2, 2, 2, 1];
assert_eq!(levels.len() as u64, rtl_expected.len() as u64);
for position in 0..rtl_expected.len() as u64 {
assert_eq!(levels[position as usize], rtl_expected[position as usize]);
}
// Without a new strong scalar, the carried AL class is returned unchanged.
levels.clear();
levels.push(bidi_pack_class(BIDI_EN, false));
levels.push(bidi_pack_class(BIDI_BN, false));
levels.push(bidi_pack_class(BIDI_CS, false));
levels.push(bidi_pack_class(BIDI_AN, false));
assert_eq!(bidi_resolve_implicit_from(levels, true, BIDI_AL), BIDI_AL);
assert_eq!(levels[0], 2);
assert_eq!(levels[1], 2);
assert_eq!(levels[2], 2);
assert_eq!(levels[3], 2);
// A line-initial NSM after BN takes sos (L) and replaces the carried AL class.
levels.clear();
levels.push(bidi_pack_class(BIDI_BN, false));
levels.push(bidi_pack_class(BIDI_NSM, false));
levels.push(bidi_pack_class(BIDI_EN, false));
assert_eq!(bidi_resolve_implicit_from(levels, false, BIDI_AL), BIDI_L);
assert_eq!(levels[0], 0);
assert_eq!(levels[1], 0);
assert_eq!(levels[2], 0);
// Reversing an empty vector is a no-op.
reverse_range(items, 0, 0);
assert!(items.is_empty());
let seed_items: [u32; 5] = [10, 20, 30, 40, 50];
for &value in seed_items.iter() {
items.push(value);
}
// Inverted, singleton, and out-of-bounds ranges leave items untouched.
reverse_range(items, 3, 2);
reverse_range(items, 1, 2);
reverse_range(items, 1, 6);
assert_eq!(items[0], 10);
assert_eq!(items[1], 20);
assert_eq!(items[2], 30);
assert_eq!(items[3], 40);
assert_eq!(items[4], 50);
reverse_range(items, 1, 4);
assert_eq!(items[0], 10);
assert_eq!(items[1], 40);
assert_eq!(items[2], 30);
assert_eq!(items[3], 20);
assert_eq!(items[4], 50);
reverse_range(items, 1, 5);
assert_eq!(items[0], 10);
assert_eq!(items[1], 50);
assert_eq!(items[2], 20);
assert_eq!(items[3], 30);
assert_eq!(items[4], 40);
// Empty and singleton run lists are no-ops for L2 reordering.
assert_eq!(BidiL2::l2_len(runs), 0);
bidi_reorder_l2(runs);
assert!(runs.is_empty());
runs.push(BidiRun { start: 0, len: 1, level: 1 });
bidi_reorder_runs_in_place(runs);
assert_eq!(runs.len() as u64, 1);
assert!(runs[0] == (BidiRun { start: 0, len: 1, level: 1 }));
// All-even runs have no odd level, so bidi_reorder_l2 leaves their order intact.
runs.clear();
runs.push(BidiRun { start: 0, len: 1, level: 0 });
runs.push(BidiRun { start: 1, len: 1, level: 2 });
runs.push(BidiRun { start: 2, len: 1, level: 0 });
bidi_reorder_l2(runs);
assert_eq!(runs[0].start, 0);
assert_eq!(runs[1].start, 1);
assert_eq!(runs[2].start, 2);
assert_eq!(BidiL2::l2_len(runs), 3);
assert_eq!(BidiL2::l2_level(runs, 1), 2);
BidiL2::l2_reverse(runs, 0, 3);
assert_eq!(runs[0].start, 2);
assert_eq!(runs[1].start, 1);
assert_eq!(runs[2].start, 0);
// Mixed levels 0, 1, 2, 2, 1 reverse level 2 first and then levels >= 1.
runs.clear();
runs.push(BidiRun { start: 0, len: 1, level: 0 });
runs.push(BidiRun { start: 1, len: 1, level: 1 });
runs.push(BidiRun { start: 2, len: 1, level: 2 });
runs.push(BidiRun { start: 3, len: 1, level: 2 });
runs.push(BidiRun { start: 4, len: 1, level: 1 });
bidi_reorder_runs_in_place(runs);
assert!(runs[0] == (BidiRun { start: 0, len: 1, level: 0 }));
assert!(runs[1] == (BidiRun { start: 4, len: 1, level: 1 }));
assert!(runs[2] == (BidiRun { start: 2, len: 1, level: 2 }));
assert!(runs[3] == (BidiRun { start: 3, len: 1, level: 2 }));
assert!(runs[4] == (BidiRun { start: 1, len: 1, level: 1 }));
bidi_reorder_l2(runs);
assert_eq!(runs[0].start, 0);
assert_eq!(runs[1].start, 1);
assert_eq!(runs[2].start, 2);
assert_eq!(runs[3].start, 3);
assert_eq!(runs[4].start, 4);
// Direct BidiL2 calls and L2 traversal on ParallelLevels keep flanking items untouched.
assert_eq!(parallel.l2_len(), 0);
let parallel_seed: [u32; 5] = [100, 1, 2, 3, 200];
for &value in parallel_seed.iter() {
parallel.items.push(value);
}
parallel.levels.push(1);
parallel.levels.push(2);
parallel.levels.push(2);
assert_eq!(parallel.l2_len(), 3);
assert_eq!(parallel.l2_level(0), 1);
assert_eq!(parallel.l2_level(1), 2);
parallel.l2_reverse(0, 2);
assert_eq!(parallel.items[0], 100);
assert_eq!(parallel.items[1], 2);
assert_eq!(parallel.items[2], 1);
assert_eq!(parallel.items[3], 3);
assert_eq!(parallel.items[4], 200);
assert_eq!(parallel.levels[0], 2);
assert_eq!(parallel.levels[1], 1);
assert_eq!(parallel.levels[2], 2);
parallel.l2_reverse(0, 2);
bidi_reorder_l2(parallel);
assert_eq!(parallel.items[0], 100);
assert_eq!(parallel.items[1], 2);
assert_eq!(parallel.items[2], 3);
assert_eq!(parallel.items[3], 1);
assert_eq!(parallel.items[4], 200);
assert_eq!(parallel.levels[0], 2);
assert_eq!(parallel.levels[1], 2);
assert_eq!(parallel.levels[2], 1);
// bidi_reorder_by_levels guards (n <= 1, base > len, n > len - base) and active slice reorder.
items.clear();
for &value in seed_items.iter() {
items.push(value);
}
levels.clear();
levels.push(1);
bidi_reorder_by_levels(items, 1, levels);
assert_eq!(items[1], 20);
assert_eq!(levels[0], 1);
levels.push(2);
levels.push(2);
bidi_reorder_by_levels(items, 6, levels);
assert_eq!(items[1], 20);
assert_eq!(levels[0], 1);
bidi_reorder_by_levels(items, 3, levels);
assert_eq!(items[1], 20);
assert_eq!(items[2], 30);
assert_eq!(items[3], 40);
assert_eq!(items[4], 50);
assert_eq!(levels[0], 1);
assert_eq!(levels[1], 2);
assert_eq!(levels[2], 2);
bidi_reorder_by_levels(items, 1, levels);
assert_eq!(items.len() as u64, 5);
assert_eq!(items[0], 10);
assert_eq!(items[1], 30);
assert_eq!(items[2], 40);
assert_eq!(items[3], 20);
assert_eq!(items[4], 50);
assert_eq!(levels.len() as u64, 3);
assert_eq!(levels[0], 2);
assert_eq!(levels[1], 2);
assert_eq!(levels[2], 1);
}

#[test]
fn bidi_implicit_resolution_and_l2_reordering_perform_zero_heap_allocations() {
rt::testing::check(|| {
let mut levels: Vec<u8> = Vec::with_capacity(24);
let mut runs = Vec::with_capacity(8);
let mut items: Vec<u32> = Vec::with_capacity(8);
let mut parallel: ParallelLevels<u32> = ParallelLevels::<u32> { items: Vec::with_capacity(8), base: 1, levels: Vec::with_capacity(8) };
exercise_bidi_reorder_zero_alloc(&mut levels, &mut runs, &mut items, &mut parallel);
Ok(())
});
}

pub(crate) fn assert_wrapped_with(text: &str, cols: u64, method: WidthMethod, want: &[Str]) {
let mut at: u64 = 0;
let mut idx: u64 = 0;
while at <= text.len() as u64 {
let line = next_wrapped_line_with(text, cols, &mut at, method);
assert!(idx < want.len() as u64);
assert!(*&text[line.start as usize..line.end as usize] == want[idx as usize]);
idx += 1;
}
assert_eq!(idx, want.len() as u64);
}

pub(crate) fn assert_wrapped(text: &str, cols: u64, want: &[Str]) {
assert_wrapped_with(text, cols, WidthMethod::Unicode, want);
}

#[test]
fn wrap_break_with_breaks_at_zwsp_and_between_cjk_glyphs_while_honoring_uax_14() {
rt::testing::check(|| {
assert_wrapped("hello\u{200B}world", 6, &[Str::lit("hello"), Str::lit("world")]);
assert_wrapped("hello\u{200B}world", 20, &[Str::lit("hello\u{200B}world")]);
assert_wrapped("\u{200B}abcd", 3, &[Str::lit("\u{200B}abc"), Str::lit("d")]);
assert_wrapped("ab\u{200B}\u{200B}cd", 3, &[Str::lit("ab"), Str::lit("cd")]);
assert_wrapped("xa \u{200B}x", 3, &[Str::lit("xa"), Str::lit("x")]);
assert_wrapped("xa\u{200B} x", 3, &[Str::lit("xa"), Str::lit("x")]);
assert_wrapped("xa\u{200B}  ", 3, &[Str::lit("xa")]);
assert_wrapped("xa \u{200B}x", 2, &[Str::lit("xa"), Str::lit("x")]);
assert_wrapped("xa \u{200B}", 2, &[Str::lit("xa")]);
assert_wrapped("xa \u{200B} ", 2, &[Str::lit("xa")]);
assert_wrapped("界\u{200B}", 1, &[Str::lit("界")]);
assert_wrapped("界\u{200B}x", 1, &[Str::lit("界"), Str::lit("x")]);
assert_wrapped("  \u{200B}abcdef", 4, &[Str::lit("  \u{200B}ab"), Str::lit("cdef")]);
assert_wrapped("  \u{200B}abcd", 2, &[Str::lit("  "), Str::lit("ab"), Str::lit("cd")]);
assert_wrapped("  \u{200B}ab", 2, &[Str::lit("  "), Str::lit("ab")]);
assert_wrapped("  abcd", 2, &[Str::lit("  "), Str::lit("ab"), Str::lit("cd")]);
assert_wrapped("  ab\u{200B}cdef", 3, &[Str::lit("  "), Str::lit("ab"), Str::lit("cde"), Str::lit("f")]);
assert_wrapped("  abcd測", 5, &[Str::lit("  "), Str::lit("abcd"), Str::lit("測")]);
assert_wrapped("  测。文字", 4, &[Str::lit("  "), Str::lit("测。"), Str::lit("文字")]);
assert_wrapped("  $中", 3, &[Str::lit("  "), Str::lit("$中")]);
assert_wrapped("  abcd%中", 5, &[Str::lit("  "), Str::lit("abcd%"), Str::lit("中")]);
assert_wrapped_with("AB 测试文字", 6, WidthMethod::Wcwidth, &[Str::lit("AB 测"), Str::lit("试文字")]);
assert_wrapped_with("测试。文字", 4, WidthMethod::Wcwidth, &[Str::lit("测"), Str::lit("试。"), Str::lit("文字")]);
for &m in [WidthMethod::Wcwidth, WidthMethod::Unicode, WidthMethod::NoZwj, WidthMethod::UnicodeWide].iter() {
assert_wrapped_with("AB カ・ナ", 6, m, &[Str::lit("AB"), Str::lit("カ・ナ")]);
assert_wrapped_with("か\u{3099}\n\nA 日本語", 4, m, &[Str::lit("か\u{3099}"), Str::new(), Str::lit("A 日"), Str::lit("本語")]);
}
assert_wrapped("测试。", 1, &[Str::lit("测"), Str::lit("试"), Str::lit("。")]);
assert_wrapped("X あっ", 5, &[Str::lit("X"), Str::lit("あっ")]);
assert_wrapped("日\u{3000}ABC", 5, &[Str::lit("日\u{3000}"), Str::lit("ABC")]);
assert_wrapped("日日\u{3000}.文", 6, &[Str::lit("日"), Str::lit("日\u{3000}."), Str::lit("文")]);
assert_wrapped("测试foo", 4, &[Str::lit("测试"), Str::lit("foo")]);
assert_wrapped("测试。foo", 6, &[Str::lit("测试。"), Str::lit("foo")]);
assert_wrapped("AB测。", 4, &[Str::lit("AB"), Str::lit("测。")]);
assert_wrapped("测试.", 4, &[Str::lit("测"), Str::lit("试.")]);
assert_wrapped("测试.文", 5, &[Str::lit("测试."), Str::lit("文")]);
assert_wrapped("测试.\u{200B}x", 4, &[Str::lit("测"), Str::lit("试.\u{200B}x")]);
assert_wrapped("あ(测)", 4, &[Str::lit("あ"), Str::lit("(测)")]);
for &br in ["「测」", "\u{301A}测\u{301B}", "\u{301D}测\u{301E}", "\u{301D}测\u{301F}"].iter() {
assert_wrapped(&rt::text(&[&"あ", &br]), 6, &[Str::lit("あ"), rt::owned(&br)]);
}
assert_wrapped("約 五%です", 5, &[Str::lit("約"), Str::lit("五%で"), Str::lit("す")]);
assert_wrapped("約￥五", 4, &[Str::lit("約"), Str::lit("￥五")]);
assert_wrapped("AB \u{323B0}\u{33479}", 5, &[Str::lit("AB \u{323B0}"), Str::lit("\u{33479}")]);
let no_before = ["%", "％", "℃", "‼", "‥", "-", "/", "|", ".", ")", "\u{2026}", "\u{301C}", "\u{303B}", "\u{303C}", "\u{31F0}", "\u{31FF}", "\u{FF67}", "\u{FF70}"];
for &ch in no_before.iter() {
assert_wrapped(&rt::text(&[&"测试", &ch, &"文"]), 4, &[Str::lit("测"), rt::text(&[&"试", &ch]), Str::lit("文")]);
}
let no_after = ["(", "$", "+", "\\", "€", "¥", "￥", "¡", "¿", "´", "\u{201A}", "\u{201E}"];
for &ch in no_after.iter() {
assert_wrapped(&rt::text(&[&"x ", &ch, &"测"]), 4, &[Str::lit("x"), rt::text(&[&ch, &"测"])]);
}
assert_wrapped("测试\u{201A}文", 4, &[Str::lit("测试"), Str::lit("\u{201A}文")]);
assert_wrapped("测试\u{201E}文", 4, &[Str::lit("测试"), Str::lit("\u{201E}文")]);
for &q in ["\"测试\"", "'测试'", "\u{201C}测试\u{201D}", "\u{00AB}测试\u{00BB}"].iter() {
assert_wrapped(&rt::text(&[&"say ", &q]), 6, &[Str::lit("say"), rt::owned(&q)]);
}
assert_wrapped("测试\u{201D}", 4, &[Str::lit("测"), Str::lit("试\u{201D}")]);
assert_wrapped("测试\u{201C}文\u{201D}", 4, &[Str::lit("测试"), Str::lit("\u{201C}文\u{201D}")]);
assert_wrapped("测试\u{201C}文\u{201D}", 5, &[Str::lit("测试"), Str::lit("\u{201C}文\u{201D}")]);
assert_wrapped("测试\u{201C}a", 4, &[Str::lit("测"), Str::lit("试\u{201C}a")]);
assert_wrapped("x a\u{201D}测", 4, &[Str::lit("x"), Str::lit("a\u{201D}测")]);
assert_wrapped("\u{201C}文\u{201D}测试", 4, &[Str::lit("\u{201C}文\u{201D}"), Str::lit("测试")]);
assert_wrapped("x \u{201C}文\u{201D}测", 6, &[Str::lit("x \u{201C}文\u{201D}"), Str::lit("测")]);
for &m in ["\u{102B}\u{103A}\u{1038}", "\u{102B}\u{0301}\u{102B}"].iter() {
assert_wrapped(&rt::text(&[&"x 中\u{201D}", &m, &"中"]), 7, &[rt::text(&[&"x 中\u{201D}", &m]), Str::lit("中")]);
}
for &g in ["\u{2060}", "\u{FEFF}", "\u{200D}"].iter() {
assert_wrapped(&rt::text(&[&"a 中", &g, &"文"]), 4, &[Str::lit("a"), rt::text(&[&"中", &g, &"文"])]);
}
for &g in ["\u{00A0}", "\u{202F}", "\u{2007}", "\u{2011}"].iter() {
assert_wrapped(&rt::text(&[&"中文", &g, &"abc"]), 6, &[Str::lit("中"), rt::text(&[&"文", &g, &"abc"])]);
assert_wrapped(&rt::text(&[&"a 中", &g, &"文"]), 5, &[Str::lit("a"), rt::text(&[&"中", &g, &"文"])]);
}
for &fmt in ["\u{200E}", "\u{200F}", "\u{2066}", "\u{2069}", "\u{061C}", "\u{200E}\u{0301}"].iter() {
assert_wrapped(&rt::text(&[&"测试", &fmt, &"。"]), 4, &[Str::lit("测"), rt::text(&[&"试", &fmt, &"。"])]);
}
assert_wrapped("x $\u{200E}中", 4, &[Str::lit("x"), Str::lit("$\u{200E}中")]);
assert_wrapped("x $\u{0001}中", 4, &[Str::lit("x"), Str::lit("$\u{0001}中")]);
assert_wrapped("あ「\u{200E}中", 4, &[Str::lit("あ"), Str::lit("「\u{200E}中")]);
assert_wrapped("x a\u{0301}中", 3, &[Str::lit("x a\u{0301}"), Str::lit("中")]);
assert_wrapped("x \"\u{0301}中", 4, &[Str::lit("x"), Str::lit("\"\u{0301}中")]);
assert_wrapped("x a\u{00A0}中", 4, &[Str::lit("x"), Str::lit("a\u{00A0}中")]);
assert_wrapped("x \u{200E}中", 2, &[Str::lit("x \u{200E}"), Str::lit("中")]);
assert_wrapped("测试\u{200E}\u{FF9E}文", 4, &[Str::lit("测"), Str::lit("试\u{200E}\u{FF9E}"), Str::lit("文")]);
let plain = ["foo/bar", "foo-bar", "100%ok", "$100", "foo\u{2025}bar", "foo\u{2026}bar", "\u{2026}foo"];
for &w in plain.iter() {
assert_wrapped(&rt::text(&[&"x ", &w]), str_width_with(w, WidthMethod::Unicode), &[Str::lit("x"), rt::owned(&w)]);
}
for &s in ["测试。文字", "测试\u{200E}\u{0301}。"].iter() {
assert_eq!(za_wrap_break_with(s, 0, s.len() as u64, 4, WidthMethod::Unicode).cols, 2);
}
let quoted = "测试\u{201C}文\u{201D}";
assert_eq!(za_wrap_break_with(quoted, 0, quoted.len() as u64, 4, WidthMethod::Unicode).cols, 4);
Ok(())
});
}
