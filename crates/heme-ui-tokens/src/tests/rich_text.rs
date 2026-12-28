//! `pkg/ui_tokens/rich_text_tests.blood`.
use crate::*;

pub(crate) fn std_metrics() -> RichFontMetrics {
// 12 pt
// 4 pt
// 9 pt
// 7 pt
RichFontMetrics { ascent: 768, descent: 256, leading: 0, cap_height: 576, x_height: 448 }
}

pub(crate) fn unit_measurer() -> FixedMeasurer {
// 10 pt (640 Pt64) per scalar, 12/4 ascent/descent (16 pt = 1024 Pt64 line height).
FixedMeasurer::new(640, std_metrics())
}

pub(crate) fn must_style(d: &mut RichDoc, s: TextStyle) -> u16 {
let Ok(ix) = d.push_style(s) else {
assert!(false);
return 0;
};
ix
}

pub(crate) fn must_text(d: &mut RichDoc, t: &str, s: u16) {
assert!(d.push_text(t, s).is_ok());
}

pub(crate) fn must_atom(d: &mut RichDoc, a: InlineAtom) {
assert!(d.push_atom(a).is_ok());
}

pub(crate) fn must_layout<M: RichMeasurer>(d: &RichDoc, max_w: i64, m: &M, out: &mut RichLayout) {
assert!(layout_rich(d, max_w, m, out).is_ok());
}

pub(crate) fn expect_layout_err(d: &RichDoc, max_w: i64, m: FixedMeasurer, out: &mut RichLayout, want: RichError) {
match layout_rich(d, max_w, &m, out) {
Err(got) => { assert!(got == want); },
Ok(_) => { assert!(false); },
}
}

pub(crate) fn run_text(d: &RichDoc, r: PositionedRun) -> Str {
if r.is_ellipsis {
return Str::from(RICH_ELLIPSIS);
}
if r.is_atom {
return Str::lit("[atom]");
}
let s: u64 = r.byte_start as u64;
let e: u64 = s + r.byte_len as u64;
assert!(rt::text::is_char_boundary(&d.text, s));
assert!(rt::text::is_char_boundary(&d.text, e));
Str::from(&d.text[s as usize..e as usize])
}

pub(crate) fn line_text(d: &RichDoc, out: &RichLayout, li: u64) -> Str {
let line: RichLine = out.lines[li as usize];
let rs: u64 = line.run_start as u64;
let re: u64 = rs + line.run_len as u64;
let mut buf: Str = Str::new();
for i in rs..re {
buf.push_str(&run_text(d, out.runs[i as usize]));
}
buf
}

#[test]
fn copy_struct_sizes_satisfy_abi_budgets() {
rt::testing::check(|| {
assert!((std::mem::size_of::<TextOverflow>() as u64) <= 8);
assert!((std::mem::size_of::<TextWrap>() as u64) <= 8);
assert!((std::mem::size_of::<TextAlign>() as u64) <= 8);
assert!((std::mem::size_of::<TextDirection>() as u64) <= 8);
assert!((std::mem::size_of::<AtomAlign>() as u64) <= 8);
assert!((std::mem::size_of::<TextStyle>() as u64) <= 64);
assert_eq!(std::mem::size_of::<RichFontMetrics>() as u64, 40);
assert_eq!(std::mem::size_of::<TextSpan>() as u64, 16);
assert_eq!(std::mem::size_of::<InlineAtom>() as u64, 32);
assert!((std::mem::size_of::<RichItem>() as u64) <= 64);
assert!((std::mem::size_of::<PositionedRun>() as u64) <= 48);
assert!((std::mem::size_of::<RichLine>() as u64) <= 64);
assert!((std::mem::size_of::<FixedMeasurer>() as u64) <= 64);
Ok(())
});
}

#[test]
fn textstyle_flags_and_richfontmetrics_helpers() {
rt::testing::check(|| {
let s = TextStyle::default();
assert!(s.weight == 400 && s.max_lines == 0 && s.line_height.raw == 0);
assert!(!s.is_italic() && !s.is_underline() && !s.is_strikethrough() && !s.is_tabular_nums());
let styled = s.with_flag(TEXT_FLAG_ITALIC).with_flag(TEXT_FLAG_TABULAR_NUMS);
assert!(styled.is_italic() && !styled.is_underline() && !styled.is_strikethrough() && styled.is_tabular_nums());
assert!(styled.has_flag(TEXT_FLAG_ITALIC | TEXT_FLAG_TABULAR_NUMS));
let fm = RichFontMetrics { ascent: 768, descent: 256, leading: 128, cap_height: 576, x_height: 448 };
assert_eq!(fm.line_height(), 1152);
assert_eq!(fm.baseline(), 832);
Ok(())
});
}

#[test]
fn empty_document_and_empty_span_produce_zero_lines() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut empty = RichDoc::new();
must_layout(&empty, 6400, &m, &mut out);
assert!(out.lines.is_empty() && out.runs.is_empty());
assert!(out.total_width == 0 && out.total_height == 0 && !out.truncated);
let s0 = must_style(&mut empty, TextStyle::default());
must_text(&mut empty, "", s0);
must_layout(&empty, 6400, &m, &mut out);
assert!(out.lines.is_empty() && out.runs.is_empty() && !out.truncated);
Ok(())
});
}

#[test]
fn words_wrapping_cross_span_glue_coalescing_and_long_word_fallback() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
let s0 = must_style(&mut d, TextStyle::default());
must_text(&mut d, "hello world", s0);
// Exact fit: 11 * 640 = 7040; coalesced into a single run.
must_layout(&d, 7040, &m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
assert_eq!(out.runs.len() as u64, 1);
assert_eq!(&*line_text(&d, &out, 0), "hello world");
assert!(out.lines[0].width == 7040 && out.total_width == 7040 && out.total_height == 1024);
// One 1/64 pt short (7039) wraps cleanly with no epsilon!
must_layout(&d, 7039, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d, &out, 0), "hello");
assert_eq!(&*line_text(&d, &out, 1), "world");
assert!(out.lines[0].width == 3200 && out.lines[1].width == 3200);
assert!(out.total_width == 3200 && out.total_height == 2048);
// Cross-span word: "hel" + bold("lo") stays together as one word before wrapping.
d.clear();
let plain = must_style(&mut d, TextStyle::default());
let bold = must_style(&mut d, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hi hel", plain);
must_text(&mut d, "lo", bold);
must_layout(&d, 6 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d, &out, 0), "hi");
assert_eq!(&*line_text(&d, &out, 1), "hello");
assert_eq!(out.lines[1].run_len, 2);
// Single word wider than max_width falls back to scalar breaking without looping.
d.clear();
let p2 = must_style(&mut d, TextStyle::default());
must_text(&mut d, "a superlongword", p2);
must_layout(&d, 5 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 4);
assert_eq!(&*line_text(&d, &out, 0), "a");
assert_eq!(&*line_text(&d, &out, 1), "super");
assert_eq!(&*line_text(&d, &out, 2), "longw");
assert_eq!(&*line_text(&d, &out, 3), "ord");
Ok(())
});
}

#[test]
fn nowrap_and_explicit_newlines_including_crlf() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
let nw = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::Clip, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefgh\r\nij\n", nw);
must_layout(&d, 5 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert!(line_text(&d, &out, 0) == "abcde" && out.lines[0].truncated);
assert!(line_text(&d, &out, 1) == "ij" && !out.lines[1].truncated);
assert!(line_text(&d, &out, 2) == "" && out.lines[2].height == 1024);
assert!(out.truncated);
assert_eq!(out.total_height, 3072);
Ok(())
});
}

#[test]
fn anywhere_wrap_max_width_0_negative_max_width_and_unicode_whitespace() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
let any = must_style(&mut d, TextStyle { wrap: TextWrap::Anywhere, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcde", any);
must_layout(&d, 2 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert_eq!(&*line_text(&d, &out, 0), "ab");
assert_eq!(&*line_text(&d, &out, 1), "cd");
assert_eq!(&*line_text(&d, &out, 2), "e");
// max_width == 0 and negative: strictly 1 scalar per line, zero infinite loops.
d.clear();
let any0 = must_style(&mut d, TextStyle { wrap: TextWrap::Anywhere, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "a😀中", any0);
must_layout(&d, 0, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert_eq!(&*line_text(&d, &out, 0), "a");
assert_eq!(&*line_text(&d, &out, 1), "😀");
assert_eq!(&*line_text(&d, &out, 2), "中");
must_layout(&d, -100, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
// Words mode with max_width == 0 also terminates cleanly.
d.clear();
let w0 = must_style(&mut d, TextStyle { wrap: TextWrap::Words, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "é中", w0);
must_layout(&d, 0, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d, &out, 0), "é");
assert_eq!(&*line_text(&d, &out, 1), "中");
// Unicode ideographic space U+3000 breaks words; NBSP U+00A0 stays glued.
d.clear();
let wu = must_style(&mut d, TextStyle { wrap: TextWrap::Words, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab\u{3000}cd", wu);
must_layout(&d, 3 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d, &out, 0), "ab");
assert_eq!(&*line_text(&d, &out, 1), "cd");
d.clear();
let wnb = must_style(&mut d, TextStyle { wrap: TextWrap::Words, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab\u{00A0}cd", wnb);
must_layout(&d, 5 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
Ok(())
});
}

#[test]
fn max_lines_with_ellipsisend_ellipsisstart_ellipsismiddle_and_clip() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
// EllipsisEnd on NoWrap
let mut d = RichDoc::new();
let s_end = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisEnd, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefgh", s_end);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 1 && out.truncated && out.lines[0].truncated);
assert_eq!(&*line_text(&d, &out, 0), "abcd…");
assert_eq!(out.lines[0].width, 5 * 640);
// EllipsisStart on NoWrap
d.clear();
let s_start = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisStart, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefgh", s_start);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.truncated && line_text(&d, &out, 0) == "…efgh");
assert!(out.runs[0].is_ellipsis);
// EllipsisMiddle on NoWrap (even & odd remaining budgets)
d.clear();
let s_mid = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisMiddle, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefgh", s_mid);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.truncated && line_text(&d, &out, 0) == "ab…gh");
must_layout(&d, 6 * 640, &m, &mut out);
assert!(out.truncated && line_text(&d, &out, 0) == "abc…gh");
// Multi-line Words clamp with max_lines == 2 + EllipsisEnd
d.clear();
let s_clamp = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 2, overflow: TextOverflow::EllipsisEnd, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello world again", s_clamp);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 2 && out.truncated);
assert!(line_text(&d, &out, 0) == "hello" && !out.lines[0].truncated);
assert!(line_text(&d, &out, 1) == "worl…" && out.lines[1].truncated);
// Exact max_lines fit does not truncate
d.clear();
let s_fit = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 2, overflow: TextOverflow::EllipsisEnd, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello world", s_fit);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 2 && !out.truncated && !out.lines[1].truncated);
// Vertical overflow with EllipsisMiddle on a short last line never duplicates characters.
d.clear();
let s_short = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, max_lines: 1, overflow: TextOverflow::EllipsisMiddle, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab\ncd", s_short);
must_layout(&d, 10 * 640, &m, &mut out);
assert!(out.lines.len() == 1 && out.truncated);
assert_eq!(&*line_text(&d, &out, 0), "ab…");
// Clip with max_lines == 1 preserves line 0 runs and marks truncated.
d.clear();
let s_clip = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 1, overflow: TextOverflow::Clip, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello world", s_clip);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 1 && out.truncated && line_text(&d, &out, 0) == "hello");
// NoWrap + max_width smaller than ellipsis width emits 0 runs without overflowing.
d.clear();
let s_tiny = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisEnd, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello", s_tiny);
must_layout(&d, 100, &m, &mut out);
assert!(out.lines.len() == 1 && out.truncated && out.lines[0].run_len == 0 && out.lines[0].width == 0);
Ok(())
});
}

#[test]
fn multi_byte_utf_8_ellipsis_truncation_never_splits_mid_codepoint() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let sample: Str = Str::lit("café😀中日本語!");
for &ov in [TextOverflow::Clip, TextOverflow::EllipsisEnd, TextOverflow::EllipsisStart, TextOverflow::EllipsisMiddle].iter() {
let mut d = RichDoc::new();
let s = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: ov, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, &sample, s);
for cols in 0u64..=10 {
let max_w: i64 = cols as i64 * 640;
must_layout(&d, max_w, &m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
assert!(out.lines[0].width <= max_w);
for &r in out.runs.iter() {
if !r.is_atom && !r.is_ellipsis {
let bs: u64 = r.byte_start as u64;
let be: u64 = bs + r.byte_len as u64;
assert!(rt::text::is_char_boundary(&d.text, bs));
assert!(rt::text::is_char_boundary(&d.text, be));
}
}
}
}
let mut d2 = RichDoc::new();
let sm = must_style(&mut d2, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisMiddle, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d2, "😀é中本", sm);
must_layout(&d2, 3 * 640, &m, &mut out);
assert_eq!(&*line_text(&d2, &out, 0), "😀…本");
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SizedMeasurer {
}

impl RichMeasurer for SizedMeasurer {
fn measure_text(&self, text: &str, style: TextStyle) -> i64 {
let n: u64 = rt::text::char_count(text);
(n as i64).saturating_mul(style.size.raw / 2)
}
fn metrics(&self, style: TextStyle) -> RichFontMetrics {
let sz: i64 = style.size.raw;
let asc: i64 = (sz * 3) / 4;
let desc: i64 = sz - asc;
RichFontMetrics { ascent: asc, descent: desc, leading: 0, cap_height: (sz * 9) / 16, x_height: sz / 2 }
}
}

#[test]
fn mixed_font_sizes_line_height_half_leading_and_inlineatom_baseline_parity_across_reorderings() {
rt::testing::check(|| {
let m = SizedMeasurer {  };
let small = TextStyle { size: Pt64::from_pt(12), line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE }; // asc 576, desc 192
let large = TextStyle { size: Pt64::from_pt(24), line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE }; // asc 1152, desc 384
let atom_base = InlineAtom { id: 1, width: 640, height: 640, baseline: 512, align: AtomAlign::Baseline, style_ix: 0 };
let atom_center = InlineAtom { id: 2, width: 640, height: 640, baseline: 0, align: AtomAlign::Center, style_ix: 0 };
let atom_top = InlineAtom { id: 3, width: 640, height: 640, baseline: 0, align: AtomAlign::Top, style_ix: 0 };
let atom_bot = InlineAtom { id: 4, width: 640, height: 640, baseline: 0, align: AtomAlign::Bottom, style_ix: 0 };
let mut d1 = RichDoc::new();
let s1 = must_style(&mut d1, small);
let l1 = must_style(&mut d1, large);
must_text(&mut d1, "a", s1);
must_atom(&mut d1, atom_base);
must_text(&mut d1, "B", l1);
must_atom(&mut d1, atom_center);
must_atom(&mut d1, atom_top);
must_atom(&mut d1, atom_bot);
let mut d2 = RichDoc::new();
let s2 = must_style(&mut d2, small);
let l2 = must_style(&mut d2, large);
must_atom(&mut d2, atom_bot);
must_atom(&mut d2, atom_top);
must_text(&mut d2, "B", l2);
must_atom(&mut d2, atom_center);
must_atom(&mut d2, atom_base);
must_text(&mut d2, "a", s2);
let mut out1 = RichLayout::new();
let mut out2 = RichLayout::new();
must_layout(&d1, 100000, &m, &mut out1);
must_layout(&d2, 100000, &m, &mut out2);
assert!(out1.lines.len() == 1 && out2.lines.len() == 1);
let ln1 = out1.lines[0];
let ln2 = out2.lines[0];
// Order-independent exact baseline & vertical metrics.
assert!(ln1.ascent == 1152 && ln1.descent == 384 && ln1.height == 1536 && ln1.baseline_y == 1152);
assert!(ln1.baseline_y == ln2.baseline_y && ln1.ascent == ln2.ascent && ln1.descent == ln2.descent && ln1.height == ln2.height);
// Individual y positions in d1:
assert_eq!(out1.runs[0].y, 1152 - 576); // small "a"
assert_eq!(out1.runs[1].y, 1152 - 512); // baseline atom
assert_eq!(out1.runs[2].y, 0); // large "B"
assert_eq!(out1.runs[3].y, (1536 - 640) / 2); // center atom
assert_eq!(out1.runs[4].y, 0); // top atom
assert_eq!(out1.runs[5].y, 1536 - 640); // bottom atom
// Tall centered atom expands line and centers the baseline group: (h + asc - desc) / 2.
let mut dt = RichDoc::new();
let st = must_style(&mut dt, small); // asc 576, desc 192, sum 768
must_text(&mut dt, "a", st);
must_atom(&mut dt, InlineAtom { id: 9, width: 640, height: 1536, align: AtomAlign::Center, baseline: 0, style_ix: 0 });
let mut outt = RichLayout::new();
must_layout(&dt, 100000, &m, &mut outt);
assert_eq!(outt.lines[0].height, 1536);
assert_eq!(outt.lines[0].baseline_y, (1536 + 576 - 192) / 2);
// Explicit line_height half-leading: 12 pt font (576/192) inside 20 pt (1280) line_height -> +256 top/bot.
let mut dlh = RichDoc::new();
let slh = must_style(&mut dlh, TextStyle { size: Pt64::from_pt(12), line_height: Pt64::from_pt(20), letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut dlh, "x", slh);
must_layout(&dlh, 100000, &m, &mut outt);
assert!(outt.lines[0].ascent == 832 && outt.lines[0].descent == 448 && outt.lines[0].height == 1280);
assert!(outt.lines[0].baseline_y == 832 && outt.runs[0].y == 0);
Ok(())
});
}

#[test]
fn textalign_start_center_and_end() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let max_w: i64 = 10 * 640; // 6400; "abcd" = 2560; slack = 3840
let mut ds = RichDoc::new();
let ss = must_style(&mut ds, TextStyle { align: TextAlign::Start, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut ds, "abcd", ss);
must_layout(&ds, max_w, &m, &mut out);
assert_eq!(out.runs[0].x, 0);
let mut dc = RichDoc::new();
let sc = must_style(&mut dc, TextStyle { align: TextAlign::Center, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut dc, "abcd", sc);
must_layout(&dc, max_w, &m, &mut out);
assert_eq!(out.runs[0].x, 1920);
let mut de = RichDoc::new();
let se = must_style(&mut de, TextStyle { align: TextAlign::End, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut de, "abcd", se);
must_layout(&de, max_w, &m, &mut out);
assert_eq!(out.runs[0].x, 3840);
Ok(())
});
}

#[test]
fn invalid_spans_and_style_indices_return_err_and_leave_output_cleared() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
// Mid-UTF-8 start byte (inside '😀', bytes 0..4).
let d_mid_start = RichDoc { text: Str::lit("😀a"), styles: vec![TextStyle::default()], items: vec![RichItem::Text(TextSpan { start: 1, len: 3, style_ix: 0, tag: 0 })] };
expect_layout_err(&d_mid_start, 6400, m, &mut out, RichError::SpanNotCharBoundary { item_ix: 0, offset: 1 });
// Mid-UTF-8 end byte (inside 'é', bytes 1..3).
let d_mid_end = RichDoc { text: Str::lit("aéb"), styles: vec![TextStyle::default()], items: vec![RichItem::Text(TextSpan { start: 0, len: 2, style_ix: 0, tag: 0 })] };
expect_layout_err(&d_mid_end, 6400, m, &mut out, RichError::SpanNotCharBoundary { item_ix: 0, offset: 2 });
// Out-of-bounds span (including u32.MAX wraparound attempt).
let d_oob = RichDoc { text: Str::lit("hi"), styles: vec![TextStyle::default()], items: vec![RichItem::Text(TextSpan { start: u32::MAX, len: 2, style_ix: 0, tag: 0 })] };
expect_layout_err(&d_oob, 6400, m, &mut out, RichError::SpanOutOfBounds { item_ix: 0, start: u32::MAX, len: 2 });
// Invalid style index on span and atom.
let mut d_bad_style = RichDoc::new();
assert!(d_bad_style.push_text("x", 0) == (Err(RichError::InvalidStyle { item_ix: 0, style_ix: 0 })));
assert!(d_bad_style.push_atom(InlineAtom { style_ix: 2, width: 0, height: 0, baseline: 0, id: 0, align: AtomAlign::Baseline }) == (Err(RichError::InvalidStyle { item_ix: 0, style_ix: 2 })));
// Also verifies invalid doc clears previously populated output.
let mut good = RichDoc::new();
let sg = must_style(&mut good, TextStyle::default());
must_text(&mut good, "stale", sg);
must_layout(&good, 6400, &m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
let d_empty_styles = RichDoc { text: Str::lit("x"), styles: Vec::new(), items: vec![RichItem::Text(TextSpan { start: 0, len: 1, style_ix: 0, tag: 0 })] };
expect_layout_err(&d_empty_styles, 6400, m, &mut out, RichError::InvalidStyle { item_ix: 0, style_ix: 0 });
assert!(out.lines.is_empty() && out.runs.is_empty());
Ok(())
});
}

#[test]
fn nowrap_max_lines_never_double_truncates_and_handles_multi_span_ellipsis() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
let s0 = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, max_lines: 1, overflow: TextOverflow::EllipsisEnd, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefgh
second line", s0);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 1 && out.truncated);
assert_eq!(&*line_text(&d, &out, 0), "abcd…");
// Multi-span + atom EllipsisMiddle
d.clear();
let sm = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::EllipsisMiddle, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
let sb = must_style(&mut d, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab", sm);
must_atom(&mut d, InlineAtom { id: 5, width: 1280, height: 640, baseline: 512, style_ix: 0, align: AtomAlign::Baseline });
must_text(&mut d, "wxyz", sb);
// Total = 2 + 2 + 4 = 8 chars; max = 5 -> head_budget=2 ("ab"), ellipsis=1, tail_budget=2 ("yz").
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.truncated && line_text(&d, &out, 0) == "ab…yz");
// Multi-line Words clamp with EllipsisStart & EllipsisMiddle.
d.clear();
let ws = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 2, overflow: TextOverflow::EllipsisStart, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello world again", ws);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 2 && line_text(&d, &out, 1) == "…orld");
d.clear();
let wm = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 2, overflow: TextOverflow::EllipsisMiddle, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "hello world again", wm);
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.lines.len() == 2 && line_text(&d, &out, 1) == "wo…ld");
Ok(())
});
}

#[test]
fn letter_spacing_is_accounted_for_when_coalescing_and_wrapping() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
// 10 pt char + 2 pt letter_spacing: "ab cd" = 5*640 + 4*128 = 3200 + 512 = 3712.
let s = must_style(&mut d, TextStyle { letter_spacing: Pt64::from_pt(2), size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab cd", s);
must_layout(&d, 3712, &m, &mut out);
assert!(out.lines.len() == 1 && out.lines[0].width == 3712);
must_layout(&d, 3711, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert!(line_text(&d, &out, 0) == "ab" && line_text(&d, &out, 1) == "cd");
Ok(())
});
}

#[test]
fn inlineatom_wrapping_in_words_mode_and_tag_preservation_on_push_text_tagged() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
let mut d = RichDoc::new();
let s = must_style(&mut d, TextStyle::default());
assert!(d.push_text_tagged("hi", s, 42) == Ok(0));
must_atom(&mut d, InlineAtom { id: 99, width: 3 * 640, height: 640, baseline: 512, style_ix: 0, align: AtomAlign::Baseline });
match d.items[0] {
RichItem::Text(span) => { assert_eq!(span.tag, 42); },
RichItem::Atom(..) => { assert!(false); },
}
must_layout(&d, 4 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d, &out, 0), "hi");
assert_eq!(&*line_text(&d, &out, 1), "[atom]");
assert!(out.runs[1].is_atom && out.runs[1].atom_id == 99);
Ok(())
});
}

#[test]
fn saturating_arithmetic_handles_extreme_i64_pt64_values_safely() {
rt::testing::check(|| {
let big_m = FixedMeasurer::new(i64::MAX, RichFontMetrics { ascent: i64::MAX, descent: i64::MAX, leading: i64::MAX, cap_height: 0, x_height: 0 });
let mut d = RichDoc::new();
let s = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "ab", s);
let mut out = RichLayout::new();
must_layout(&d, i64::MAX, &big_m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
assert_eq!(out.lines[0].width, i64::MAX);
assert_eq!(out.lines[0].height, i64::MAX);
Ok(())
});
}

pub(crate) fn warm_relayout(doc: &RichDoc, m: FixedMeasurer, out: &mut RichLayout) -> u64 {
let _budget = AllocBudget::new(0);
let mut acc: u64 = 0;
for i in 0u64..8 {
out.clear();
let w: i64 = (10 + (i % 4) as i64) * 640;
let _ = layout_rich(doc, w, &m, out);
acc += out.lines.len() as u64 + out.runs.len() as u64;
}
acc
}

#[test]
fn warm_clear_layout_rich_allocates_zero_heap_memory() {
rt::testing::check(|| {
let m = unit_measurer();
let mut d = RichDoc::new();
let s0 = must_style(&mut d, TextStyle { wrap: TextWrap::Words, max_lines: 3, overflow: TextOverflow::EllipsisMiddle, align: TextAlign::Center, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
let s1 = must_style(&mut d, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
// Deliberately > 23 bytes so the backing string is heap-allocated (not SSO).
must_text(&mut d, "The quick brown fox jumps ", s0);
must_atom(&mut d, InlineAtom { id: 7, width: 1280, height: 1024, baseline: 768, style_ix: 0, align: AtomAlign::Baseline });
must_text(&mut d, " over the lazy dog café😀日本語 and keeps going!", s1);
let mut out = RichLayout::new();
// Warm across the widest/narrowest widths so scratch and output vectors reach peak capacity.
for w_cols in 10u64..=13 {
must_layout(&d, w_cols as i64 * 640, &m, &mut out);
}
let total = warm_relayout(&d, m, &mut out);
assert!(total > 0);
Ok(())
});
}

#[test]
fn textoverflow_fadeend_clips_without_ellipsis_and_sets_clamped_fade_width_only_on_horizontal_overflow() {
rt::testing::check(|| {
let m = unit_measurer();
let mut d = RichDoc::new();
let s0 = must_style(&mut d, TextStyle { wrap: TextWrap::NoWrap, overflow: TextOverflow::FadeEnd(1280), size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d, "abcdefghij", s0);
let mut out = RichLayout::new();
// Fits comfortably -> not truncated, fade_width == 0.
must_layout(&d, 10 * 640, &m, &mut out);
assert!(out.lines.len() == 1 && !out.truncated);
assert!(!out.lines[0].truncated && out.lines[0].fade_width == 0);
assert_eq!(&*line_text(&d, &out, 0), "abcdefghij");
// Overflows -> clipped to 5 chars, no ellipsis run, fade_width == 1280.
must_layout(&d, 5 * 640, &m, &mut out);
assert!(out.truncated && out.lines[0].truncated && out.lines[0].fade_width == 1280);
assert_eq!(&*line_text(&d, &out, 0), "abcde");
assert!(!out.runs[0].is_ellipsis);
// Narrower than fade width -> fade_width clamped to limit.
must_layout(&d, 640, &m, &mut out);
assert!(out.lines[0].truncated && out.lines[0].fade_width == 640);
// Vertical max_lines overflow where the kept line itself fits -> truncated true, fade_width == 0.
let mut d2 = RichDoc::new();
let s_ml = must_style(&mut d2, TextStyle { wrap: TextWrap::Words, max_lines: 1, overflow: TextOverflow::FadeEnd(1280), size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, weight: 400, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d2, "hi there", s_ml);
must_layout(&d2, 5 * 640, &m, &mut out);
assert!(out.truncated && out.lines[0].truncated && out.lines[0].fade_width == 0);
assert_eq!(&*line_text(&d2, &out, 0), "hi");
Ok(())
});
}

#[test]
fn textdirection_auto_ltr_rtl_reorders_runs_via_uax_9_w7_n1_n2_i2_l2_mirrors_alignment_and_stays_zero_alloc_warm() {
rt::testing::check(|| {
let m = unit_measurer();
let mut out = RichLayout::new();
// Auto on ASCII stays LTR and Start-aligned at x == 0.
let mut d_asc = RichDoc::new();
let s_auto = must_style(&mut d_asc, TextStyle { direction: TextDirection::Auto, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_asc, "hello 123", s_auto);
must_layout(&d_asc, 20 * 640, &m, &mut out);
assert!(!out.lines[0].rtl && out.runs[0].x == 0);
assert_eq!(&*line_text(&d_asc, &out, 0), "hello 123");
// Auto on Arabic + embedded LTR with W7 digits ("مرحبا foo123 bar").
let mut d_rtl = RichDoc::new();
let s_r0 = must_style(&mut d_rtl, TextStyle { direction: TextDirection::Auto, align: TextAlign::Start, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, flags: TEXT_FLAG_NONE });
let s_bold = must_style(&mut d_rtl, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d_rtl, "مرحبا ", s_r0);
must_text(&mut d_rtl, "foo123", s_bold);
must_text(&mut d_rtl, " bar", s_r0);
must_layout(&d_rtl, 30 * 640, &m, &mut out);
assert!(out.lines[0].rtl);
assert_eq!(&*line_text(&d_rtl, &out, 0), "foo123 bar مرحبا");
// Start in RTL right-aligns to slack.
let l0 = out.lines[0];
assert_eq!(out.runs[0].x, 30 * 640 - l0.width);
// Pure Arabic + separate digit runs (123 456 -> 456 123 in RTL, N2/I2 without W7).
let mut d_num = RichDoc::new();
let s_r1 = must_style(&mut d_num, TextStyle { direction: TextDirection::Auto, align: TextAlign::End, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, flags: TEXT_FLAG_NONE });
must_text(&mut d_num, "مرحبا 123 456", s_r1);
must_layout(&d_num, 30 * 640, &m, &mut out);
assert!(out.lines[0].rtl && out.runs[0].x == 0);
assert_eq!(&*line_text(&d_num, &out, 0), "456 123 مرحبا");
// UAX #9 W2/W4/W5: AL turns following EN into AN (so %/$ stay outside the number), R keeps
// EN; separators bind across BN and only a single separator joins digits.
let w45_cases: [(Str, Str); 20] = [(Str::lit("مرحبا 10:30"), Str::lit("10:30 مرحبا")), (Str::lit("مرحبا 3.14"), Str::lit("3.14 مرحبا")), (Str::lit("مرحبا 1,000.50"), Str::lit("1,000.50 مرحبا")), (Str::lit("مرحبا 50%"), Str::lit("%50 مرحبا")), (Str::lit("مرحبا $50"), Str::lit("50$ مرحبا")), (Str::lit("مرحبا 10:30 20:45"), Str::lit("20:45 10:30 مرحبا")), (Str::lit("مرحبا 1+2"), Str::lit("2+1 مرحبا")), (Str::lit("مرحبا 1:\u{FE0E}2"), Str::lit("2:\u{FE0E}1 مرحبا")), (Str::lit("مرحبا \u{1F469}\u{200D}\u{1F4BB}"), Str::lit("\u{1F469}\u{200D}\u{1F4BB} مرحبا")), (Str::lit("مرحبا ب\u{200D}"), Str::lit("ب\u{200D} مرحبا")), (Str::lit("مرحبا ب\u{200D}\u{064E}"), Str::lit("ب\u{200D}\u{064E} مرحبا")), (Str::lit("مرحبا !"), Str::lit("! مرحبا")), (Str::lit("שלום 50%"), Str::lit("50% שלום")), (Str::lit("שלום $50"), Str::lit("$50 שלום")), (Str::lit("שלום 1\u{200B}+\u{200B}2"), Str::lit("1\u{200B}+\u{200B}2 שלום")), (Str::lit("שלום $\u{200B}50"), Str::lit("$\u{200B}50 שלום")), (Str::lit("שלום 1++2"), Str::lit("2++1 שלום")), (Str::lit("שלום 1+\u{0301}2"), Str::lit("2+\u{0301}1 שלום")), (Str::lit("שלום 1.\u{0301}2"), Str::lit("2.\u{0301}1 שלום")), (Str::lit("مرحبا 1\u{00AD}:\u{00AD}2"), Str::lit("1\u{00AD}:\u{00AD}2 مرحبا"))];
for (src, want) in w45_cases.iter() {
let mut dc = RichDoc::new();
let sc = must_style(&mut dc, TextStyle { direction: TextDirection::Auto, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut dc, src, sc);
must_layout(&dc, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&dc, &out, 0), AsRef::<str>::as_ref(&want));
}
// Forced RTL: isolate formatters and ZWSP reset to the paragraph level under L1.
let mut d_iso_pair = RichDoc::new();
let s_iso_pair = must_style(&mut d_iso_pair, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_iso_pair, "hi\u{200B}\u{2066}\u{2069}", s_iso_pair);
must_layout(&d_iso_pair, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_iso_pair, &out, 0), "\u{2066}\u{2069}\u{200B}hi");
// W7 after L keeps trailing terminator with digits ("مرحبا foo 50%").
let mut d_w7 = RichDoc::new();
let s_w7 = must_style(&mut d_w7, TextStyle { direction: TextDirection::Auto, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_w7, "مرحبا foo 50%", s_w7);
must_layout(&d_w7, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_w7, &out, 0), "foo 50% مرحبا");
// Carry prev_strong (L) across a soft wrap while resetting on an explicit newline.
let mut d_wrap = RichDoc::new();
let s_wrap = must_style(&mut d_wrap, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_wrap, "abcde 123 456\n123 456", s_wrap);
must_layout(&d_wrap, 7 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert_eq!(&*line_text(&d_wrap, &out, 1), "123 456");
assert_eq!(&*line_text(&d_wrap, &out, 2), "456 123");
// Carry prev_strong (AL) across a soft wrap in Arabic while resetting to R on an explicit newline.
let mut d_wrap_al = RichDoc::new();
let s_wrap_al = must_style(&mut d_wrap_al, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_wrap_al, "مرحبا 50%\n50%", s_wrap_al);
must_layout(&d_wrap_al, 6 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert_eq!(&*line_text(&d_wrap_al, &out, 0), "مرحبا");
assert_eq!(&*line_text(&d_wrap_al, &out, 1), "%50");
assert_eq!(&*line_text(&d_wrap_al, &out, 2), "50%");
// Forced RTL ZWJ emoji cluster is measured and emitted as one intact run.
let mut d_zwj = RichDoc::new();
let s_zwj = must_style(&mut d_zwj, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_zwj, "\u{1F469}\u{200D}\u{1F4BB}", s_zwj);
must_layout(&d_zwj, 30 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 1);
assert_eq!(out.runs.len() as u64, 1);
assert_eq!(&*line_text(&d_zwj, &out, 0), "\u{1F469}\u{200D}\u{1F4BB}");
// ZWJ cluster sharing a span with Arabic + space stays intact after split measurement.
let mut d_zwj2 = RichDoc::new();
let s_zwj2 = must_style(&mut d_zwj2, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_zwj2, "مرحبا \u{1F469}\u{200D}\u{1F4BB}", s_zwj2);
must_layout(&d_zwj2, 30 * 640, &m, &mut out);
assert_eq!(out.runs.len() as u64, 3);
assert_eq!(&*run_text(&d_zwj2, out.runs[0]), "\u{1F469}\u{200D}\u{1F4BB}");
assert_eq!(&*line_text(&d_zwj2, &out, 0), "\u{1F469}\u{200D}\u{1F4BB} مرحبا");
// Forced RTL isolate-formatter L1 reset keeps "abc" LTR while moving the tail to the start.
let mut d_iso = RichDoc::new();
let s_iso = must_style(&mut d_iso, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_iso, "abc\u{200B}\u{2066}", s_iso);
must_layout(&d_iso, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_iso, &out, 0), "\u{2066}\u{200B}abc");
assert_eq!(out.runs.len() as u64, 3);
// Whitespace + trailing NSM must not reset preceding BN under L1.
let mut d_ws_nsm = RichDoc::new();
let s_ws_nsm = must_style(&mut d_ws_nsm, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_ws_nsm, "abc\u{200B} \u{0301}", s_ws_nsm);
must_layout(&d_ws_nsm, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_ws_nsm, &out, 0), " \u{0301}abc\u{200B}");
// Isolate formatter ON | L1 stays separate from adjacent plain ON.
let mut d_iso_on = RichDoc::new();
let s_iso_on = must_style(&mut d_iso_on, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_iso_on, "abc\u{200B}\u{2066}!", s_iso_on);
must_layout(&d_iso_on, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_iso_on, &out, 0), "!\u{2066}abc\u{200B}");
// UAX #29 Prepend scalar + strong Arabic letter keeps AL context for W2.
let mut d_prepend = RichDoc::new();
let s_prepend = must_style(&mut d_prepend, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_prepend, "\u{0600}ب 50%", s_prepend);
must_layout(&d_prepend, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_prepend, &out, 0), "%50 \u{0600}ب");
// Tag-sequence subdivision flags stay ON (not promoted to L).
let mut d_flag_heb = RichDoc::new();
let s_flag_heb = must_style(&mut d_flag_heb, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_flag_heb, "ש \u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F} 123", s_flag_heb);
must_layout(&d_flag_heb, 40 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_flag_heb, &out, 0), "123 \u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F} ש");
let mut d_flag_ar = RichDoc::new();
let s_flag_ar = must_style(&mut d_flag_ar, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_flag_ar, "مرحبا \u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F} 50%", s_flag_ar);
must_layout(&d_flag_ar, 40 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_flag_ar, &out, 0), "%50 \u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F} مرحبا");
// Unenumerated combining marks (U+093C, U+1AB0) do not promote ON/EN bases to L.
let mut d_nukta = RichDoc::new();
let s_nukta = must_style(&mut d_nukta, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_nukta, "שלום !\u{093C} 12", s_nukta);
must_layout(&d_nukta, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_nukta, &out, 0), "12 !\u{093C} שלום");
let mut d_ext_nsm = RichDoc::new();
let s_ext_nsm = must_style(&mut d_ext_nsm, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_ext_nsm, "שלום 1\u{1AB0} 12", s_ext_nsm);
must_layout(&d_ext_nsm, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_ext_nsm, &out, 0), "12 1\u{1AB0} שלום");
// Non-NSM Extend scalars (Fitzpatrick modifier) also demote WS/ES to ON.
let mut d_ws_fitz = RichDoc::new();
let s_ws_fitz = must_style(&mut d_ws_fitz, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_ws_fitz, "abc\u{200B} \u{1F3FB}", s_ws_fitz);
must_layout(&d_ws_fitz, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_ws_fitz, &out, 0), " \u{1F3FB}abc\u{200B}");
let mut d_es_fitz = RichDoc::new();
let s_es_fitz = must_style(&mut d_es_fitz, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_es_fitz, "שלום 1+\u{1F3FB}2", s_es_fitz);
must_layout(&d_es_fitz, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_es_fitz, &out, 0), "2+\u{1F3FB}1 שלום");
// Cross-span BN in W4/W5: terminators and separators bind to digits across span boundaries.
let mut d_bn1 = RichDoc::new();
let s_bn1 = must_style(&mut d_bn1, TextStyle { direction: TextDirection::Auto, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
let s_bn1_bold = must_style(&mut d_bn1, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d_bn1, "שלום $", s_bn1);
must_text(&mut d_bn1, "\u{200B}50", s_bn1_bold);
must_layout(&d_bn1, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_bn1, &out, 0), "$\u{200B}50 שלום");
let mut d_bn2 = RichDoc::new();
let s_bn2 = must_style(&mut d_bn2, TextStyle { direction: TextDirection::Auto, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
let s_bn2_bold = must_style(&mut d_bn2, TextStyle { weight: 700, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, direction: TextDirection::Ltr, flags: TEXT_FLAG_NONE });
must_text(&mut d_bn2, "שלום 1", s_bn2);
must_text(&mut d_bn2, "\u{200B}+", s_bn2_bold);
must_text(&mut d_bn2, "\u{200B}2", s_bn2);
must_layout(&d_bn2, 30 * 640, &m, &mut out);
assert_eq!(&*line_text(&d_bn2, &out, 0), "1\u{200B}+\u{200B}2 שלום");
// Discarded trailing whitespace before a newline still resets prev_strong to R.
let mut d_ws_break = RichDoc::new();
let s_ws_break = must_style(&mut d_ws_break, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_ws_break, "مرحبا \n50%", s_ws_break);
must_layout(&d_ws_break, 5 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 2);
assert_eq!(&*line_text(&d_ws_break, &out, 1), "50%");
let mut d_empty_break = RichDoc::new();
let s_empty_break = must_style(&mut d_empty_break, TextStyle { direction: TextDirection::Rtl, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, wrap: TextWrap::Words, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_empty_break, "مرحبا\n\n50%", s_empty_break);
must_layout(&d_empty_break, 5 * 640, &m, &mut out);
assert_eq!(out.lines.len() as u64, 3);
assert_eq!(&*line_text(&d_empty_break, &out, 2), "50%");
// Clipped TextWrap.NoWrap line still resets prev_strong to R on an explicit newline.
let mut d_clip = RichDoc::new();
let s_clip = must_style(&mut d_clip, TextStyle { direction: TextDirection::Rtl, wrap: TextWrap::NoWrap, size: Pt64 { raw: 896 }, line_height: Pt64 { raw: 0 }, letter_spacing: Pt64 { raw: 0 }, color: TOK_INK_TEXT, font: FontSlot::Ui, max_lines: 0, weight: 400, overflow: TextOverflow::Clip, align: TextAlign::Start, flags: TEXT_FLAG_NONE });
must_text(&mut d_clip, "مرحبا\n50%", s_clip);
must_layout(&d_clip, 3 * 640, &m, &mut out);
assert!(out.lines.len() == 2 && out.lines[0].truncated);
assert_eq!(&*line_text(&d_clip, &out, 1), "50%");
// Warm RTL relayout allocates zero heap memory.
for w_cols in 10u64..=13 {
must_layout(&d_rtl, w_cols as i64 * 640, &m, &mut out);
}
assert!(warm_relayout(&d_rtl, m, &mut out) > 0);
Ok(())
});
}

/// 24-byte prefix pushing the combined probe string past the 23-byte inline `str` threshold.
pub(crate) const CLUSTER_PROBE_PREFIX: &str = "0123456789abcdef01234567";

/// Byte offsets from `base`: A(0..1) ' '(1..2) U+0301(2..4) U+05D0(4..6) U+05B0(6..8)
/// U+0600(8..10) U+0628(10..12) U+2066(12..15) U+200B(15..18) '+'(18..19) U+1F3FB(19..23)
/// U+20AC(23..26).
pub(crate) const CLUSTER_PROBE_CLUSTERS: &str = "A \u{0301}\u{05D0}\u{05B0}\u{0600}\u{0628}\u{2066}\u{200B}+\u{1F3FB}\u{20AC}";

pub(crate) fn exercise_cluster_packed_bidi_zero_alloc(heap_text: &str, base: u64) {
let _budget = AllocBudget::new(0);
assert_eq!(heap_text.len() as u64, base + CLUSTER_PROBE_CLUSTERS.len() as u64);
// Empty and inverted ranges decode zero scalars and yield BN with the L1 reset bit.
assert_eq!(cluster_packed_bidi(heap_text, base, base), (BIDI_BN | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base + 4, base + 2), (BIDI_BN | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base, base + 1), BIDI_L);
assert_eq!(cluster_packed_bidi(heap_text, base + 1, base + 2), (BIDI_WS | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base + 1, base + 4), BIDI_ON);
assert_eq!(cluster_packed_bidi(heap_text, base + 2, base + 4), BIDI_NSM);
assert_eq!(cluster_packed_bidi(heap_text, base + 4, base + 8), BIDI_R);
assert_eq!(cluster_packed_bidi(heap_text, base + 8, base + 12), BIDI_AL);
assert_eq!(cluster_packed_bidi(heap_text, base + 12, base + 15), (BIDI_ON | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base + 12, base + 18), (BIDI_ON | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base + 15, base + 18), (BIDI_BN | BIDI_ORIG_L1_RESET));
assert_eq!(cluster_packed_bidi(heap_text, base + 18, base + 19), BIDI_ES);
assert_eq!(cluster_packed_bidi(heap_text, base + 18, base + 23), BIDI_ON);
assert_eq!(cluster_packed_bidi(heap_text, base + 23, base + 26), BIDI_ET);
// Truncated multi-byte sequence and stray continuation byte decode lossily to U+FFFD (ON).
assert_eq!(cluster_packed_bidi(heap_text, base + 23, base + 25), BIDI_ON);
assert_eq!(cluster_packed_bidi(heap_text, base + 24, base + 25), BIDI_ON);
// Inline (<= 23-byte) string containing ASCII base plus combining mark.
assert_eq!(cluster_packed_bidi("a\u{0301}", 0, 3), BIDI_L);
}

#[test]
fn cluster_packed_bidi_performs_zero_heap_allocations() {
rt::testing::check(|| {
let base = CLUSTER_PROBE_PREFIX.len() as u64;
let mut heap_text = Str::with_capacity((base + CLUSTER_PROBE_CLUSTERS.len() as u64) as usize);
heap_text.push_str(CLUSTER_PROBE_PREFIX);
heap_text.push_str(CLUSTER_PROBE_CLUSTERS);
exercise_cluster_packed_bidi_zero_alloc(&heap_text, base);
Ok(())
});
}
