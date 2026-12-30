//! `pkg/md/render_ansi_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_block::*;
#[allow(unused_imports)]
use crate::tests_gfm::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_md::*;
#[allow(unused_imports)]
use crate::tests_raw::*;
#[allow(unused_imports)]
use crate::tests_reference::*;

pub(crate) fn has_any_c0_or_c1_escape(s: &str) -> bool {
let mut i: u64 = 0;
while i < s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b == 27 {
i = heme_ansi::sequence_end(s.as_bytes(), i);
continue;
}
if (b < 32 && b != 9 && b != 10) || b == 127 {
return true;
}
if b == 0xC2 && i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] >= 0x80 && s.as_bytes()[(i + 1) as usize] <= 0x9F {
return true;
}
i = i + 1;
}
false
}

pub(crate) fn ans_fit(s: &str, width: u64) -> Str {
if ans_width(s) <= width {
return rt::owned(&s);
}
let (i, _) = ans_fit_prefix(s, width);
let mut out: Vec<u8> = Vec::with_capacity((i + 4) as usize);
rt::push_bytes(&mut out, (&s[..i as usize]).as_bytes());
rt::push_bytes(&mut out, "\x1b[0m".as_bytes());
rt::vec_::into_str_lossy(out)
}

pub(crate) fn ans_wrap(s: &str, width: u64) -> Str {
if width == 0 {
return rt::owned(&s);
}
let mut out: Vec<u8> = Vec::with_capacity(s.len());
if !ans_wrap_ascii_into(&mut out, s.as_bytes(), width) {
ans_wrap_bytes_into(&mut out, s.as_bytes(), width);
}
rt::vec_::into_str_lossy(out)
}

#[test]
fn ansi_default_width_headings_nested_emphasis_links_and_images() {
rt::testing::check(|| {
let long = rt::text::repeat("alpha ", 20);
let w0 = to_ansi(&long, 0);
assert_eq!(&*w0, &*to_ansi(&long, 80));
assert!(w0 != to_ansi(&long, 40));
assert!(w0.contains("\nalpha"));
for line in rt::text::split(&w0, "\n").iter() {
assert!(ans_width(line) <= 80);
}
assert_eq!(ans_width(rt::text::trim_view(&to_ansi("---", 0))), 60);
// H1/H2 are bold + underline; H3 is bold without underline.
let h1: Str = to_ansi("# One", 40);
let h2: Str = to_ansi("## Two", 40);
let h3: Str = to_ansi("### Three", 40);
assert!(has(&h1, "\x1b[1m\x1b[4mOne\x1b[0m"));
assert!(has(&h2, "\x1b[1m\x1b[4mTwo\x1b[0m"));
assert!(has(&h3, "\x1b[1mThree\x1b[0m"));
assert!(!has(&h3, "\x1b[4m"));
// Nested emphasis closes each SGR attribute independently.
let em: Str = to_ansi("*a **b** ~~c~~*", 80);
assert!(has(&em, "\x1b[3ma \x1b[1mb\x1b[22m \x1b[9mc\x1b[29m\x1b[23m"));
// Links show dimmed URL except for fragments, autolinks and all-control targets.
assert!(has(&to_ansi("[go](https://e.test)", 80), "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m"));
assert_eq!(&*to_ansi("[top](#top)", 80), "\x1b[4mtop\x1b[24m\n");
assert_eq!(&*to_ansi("<https://e.test>", 80), "\x1b[4mhttps://e.test\x1b[24m\n");
assert_eq!(&*to_ansi("[x](<\x07\x1b>)", 80), "\x1b[4mx\x1b[24m\n");
// Image renders dimmed alt tag.
assert_eq!(&*to_ansi("![logo](/logo.png)", 80), "\x1b[2m[image: logo]\x1b[22m\n");
// Rule clamps at 60 columns and respects narrower widths.
assert_eq!(ans_width(&to_ansi("---", 100)), 60);
assert_eq!(ans_width(&to_ansi("---", 10)), 10);
Ok(())
});
}

#[test]
fn ansi_strips_osc_8_csi_c0_and_c1_control_injection_across_every_construct() {
rt::testing::check(|| {
let payload: Str = Str::lit("\x00\x07\x08\x0b\x0c\x1b]8;;https://evil.test\x07bad\x1b]8;;\x1b\\\x1b[31m\x7f\u{0080}\u{009b}2J\u{009d}0;t\u{009c}");
let doc: Str = rt::text(&[&"# H", &payload, &"\n\nP", &payload, &"\n\n`", &payload, &"`\n\n[link", &payload, &"](<https://e.test/", &payload, &">)\n\n![alt", &payload, &"](/i.png)\n\n> q", &payload, &"\n\n- li", &payload, &"\n\n| th", &payload, &" |\n|---|\n| td", &payload, &" |\n\n```\ncode", &payload, &"\nline2\n```\n"]);
let out: Str = to_ansi(&doc, 80);
assert!(!has(&out, "\x1b]"));
assert!(!has(&out, "\x1b[31m"));
assert!(!has(&out, "\x07"));
assert!(!has(&out, "\x08"));
assert!(!has(&out, "\x00"));
assert!(!has(&out, "\x7f"));
assert!(!has(&out, "\u{009b}"));
assert!(!has(&out, "\u{009c}"));
assert!(!has(&out, "\u{009d}"));
assert!(!has_any_c0_or_c1_escape(&out));
// Tab and NBSP (U+00A0, just above C1 U+009F) are preserved.
let keep: Str = to_ansi("a\tb\u{00a0}c", 80);
assert!(has(&keep, "a\tb\u{00a0}c"));
Ok(())
});
}

#[test]
fn ansi_strips_complete_control_strings_before_parsing_markdown_and_preserves_its_own_styles() {
rt::testing::check(|| {
let strings = "\x1bP**dcs**\x07tail\x1b\\\x1bX[sos](url)\x1b\\\x1b^pm\x1b\\\x1b_apc\x1b\\";
assert_eq!(&*to_ansi(&rt::text(&[&"日", &strings, &"☃ **bold**"]), 80), "日☃ \x1b[1mbold\x1b[22m\n");
assert_eq!(&*to_ansi("a\x1b]8;;url\x07link\x1b]8;;\x1b\\b", 80), "alinkb\n");
assert_eq!(&*to_ansi("a\x1bc\x1b(0b\x1b☃\x1b[31m!", 80), "ab☃!\n");
assert_eq!(&*to_ansi("a\x1bPpayload\nstill hidden\x1b\\b", 80), "a\nb\n");
assert_eq!(&*to_ansi("a\x1bPtail", 80), "a\n");
assert_eq!(&*to_ansi("a\x1b_tail\x1b", 80), "a\n");
assert_eq!(&*to_ansi("a\x1b", 80), "a\n");
assert_eq!(ans_width(&rt::text(&[&"a", &strings, &"b"])), 2);
assert_eq!(&*ans_fit(&rt::text(&[&"a", &strings, &"bc"]), 2), &*rt::text(&[&"a", &strings, &"b\x1b[0m"]));
Ok(())
});
}

#[test]
fn ansi_interrupted_escapes_cannot_consume_fenced_text_on_the_second_pass() {
rt::testing::check(|| {
let doc = "```\na\x1b[\x1b[31m12345\nb\x1b(\x1b[0mXYZ\n```";
assert_eq!(&*to_ansi(doc, 80), &*to_ansi("```\na12345\nbXYZ\n```", 80));
Ok(())
});
}

#[test]
fn ansi_recognizes_utf_8_c1_strings_without_consuming_ordinary_continuation_bytes() {
rt::testing::check(|| {
let controls = "\u{90}dcs\u{9c}\u{98}sos\u{9c}\u{9e}pm\u{9c}\u{9f}apc\u{9c}\u{9b}2J\u{9d}osc\u{9c}";
let text = rt::text(&[&"Д", &controls, &"界\u{a0}🚀"]);
assert_eq!(&*to_ansi(&text, 80), "Д界\u{a0}🚀\n");
assert_eq!(&*ans_clean_str(text.as_bytes()), "Д界\u{a0}🚀");
assert_eq!(ans_width(&text), ans_width("Д界\u{a0}🚀"));
Ok(())
});
}

#[test]
fn ansi_unicode_display_width_covers_cjk_fullwidth_emoji_zwj_flags_and_combining_marks() {
rt::testing::check(|| {
assert_eq!(ans_width("abc"), 3);
assert_eq!(ans_width("日本語"), 6);
assert_eq!(ans_width("ＡＢ"), 4);
assert_eq!(ans_width("🚀"), 2);
assert_eq!(ans_width("👨‍👩‍👧‍👦"), 2);
assert_eq!(ans_width("🇺🇸"), 2);
assert_eq!(ans_width("e\u{0301}"), 1);
assert_eq!(ans_width("\x1b[1m日本語\x1b[0m"), 6);
// ans_fit never splits a grapheme cluster and never exceeds target width.
let samples: Vec<Str> = vec![Str::lit("日本語abc"), Str::lit("e\u{0301}x"), Str::lit("🚀✨ok"), Str::lit("👨‍👩‍👧‍👦!"), Str::lit("🇺🇸gb"), Str::lit("\x1b[36m日本語\x1b[39m")];
for s in samples.iter() {
for w in 0u64..10 {
let fitted: Str = ans_fit(s, w);
assert!(ans_width(&fitted) <= w);
}
}
assert_eq!(&*ans_fit("日本語", 5), "日本\x1b[0m");
assert_eq!(&*ans_fit("日本語", 1), "\x1b[0m");
assert_eq!(&*ans_fit("e\u{0301}x", 1), "e\u{0301}\x1b[0m");
// ans_wrap breaks before a wide CJK char that would overflow the line width.
assert_eq!(&*ans_wrap("a \u{65e5}\u{672c}\u{8a9e} b", 5), "a\n\u{65e5}\u{672c}\n\u{8a9e} b");
assert_eq!(&*ans_wrap("a \u{65e5}\u{672c} b", 5), "a\n\u{65e5}\u{672c}\nb");
// Preserves ANSI escapes across line breaks.
let styled: Str = Str::lit("\x1b[1mhello world again\x1b[22m");
let wrapped: Str = ans_wrap(&styled, 11);
assert_eq!(&*wrapped, "\x1b[1mhello world\nagain\x1b[22m");
Ok(())
});
}

#[test]
fn ansi_lists_render_empty_items_on_separate_lines_numbers_and_checkboxes() {
rt::testing::check(|| {
let empty_items: Str = to_ansi("-\n- b", 40);
assert_eq!(count(&empty_items, "\n"), 2);
assert!(has(&empty_items, "• \x1b[22m\n"));
let ordered: Str = to_ansi("3. first\n4. second", 40);
assert!(has(&ordered, "3.\x1b[22m first\n"));
assert!(has(&ordered, "4.\x1b[22m second\n"));
let tasks: Str = to_ansi("- [ ] todo\n- [x] done", 40);
assert!(has(&tasks, "[ ] todo\n"));
assert!(has(&tasks, "[x] done\n"));
Ok(())
});
}

#[test]
fn ansi_tables_align_cjk_emoji_widths_keep_single_line_rows_and_shrink_huge_tables_fast() {
rt::testing::check(|| {
// CJK and ASCII rows must produce identical total display width on every row.
let cjk: Str = to_ansi("| 名前 | 値 |\n|:--|--:|\n| 日本 | 42 |\n| ab | 1 |", 40);
let lines = rt::text::lines_views(&cjk);
assert_eq!(lines.len() as u64, 4);
let w0: u64 = ans_width(lines[0]);
assert_eq!(ans_width(lines[1]), w0);
assert_eq!(ans_width(lines[2]), w0);
assert_eq!(ans_width(lines[3]), w0);
// Center alignment pads both sides.
let centered: Str = to_ansi("| title |\n|:-----:|\n| x |", 40);
assert!(has(&centered, "  x  "));
// Long cell with spaces truncates onto ONE row without injecting a raw newline.
let long_cell: Str = to_ansi("| one two three four five six | b |\n|---|---|\n| alpha beta gamma delta | 1 |", 24);
assert_eq!(rt::text::lines_views(&long_cell).len() as u64, 3);
// Tiny widths never underflow or trap.
for w in 1u64..12 {
let tiny: Str = to_ansi("| 日本語 | rocket 🚀 |\n|---|---|\n| a | b |", w);
assert!(has(&tiny, "│"));
}
// Huge multi-column table shrinks in O(cols log max_w), not O(cols * sum_w).
let big_cell: Str = rt::text::repeat("x", 10000);
let big_tbl: Str = rt::text(&[&"| ", &big_cell, &" | ", &big_cell, &" | ", &big_cell, &" |\n|---|---|---|\n| ", &big_cell, &" | ", &big_cell, &" | ", &big_cell, &" |"]);
// Finishes under 2M steps.
let big_out: Str = ansi_within_25m(&big_tbl, 60);
let big_lines = rt::text::lines_views(&big_out);
assert_eq!(big_lines.len() as u64, 3);
assert!(ans_width(big_lines[1]) <= 60);
Ok(())
});
}

#[test]
fn html_and_ansi_rendering_are_deterministic_across_varied_documents() {
rt::testing::check(|| {
let corpus: Vec<Str> = vec![Str::new(), Str::lit("# Heading\n\nPara with *em*, **strong**, ~~del~~, `code`, [link](https://e.test \"t\"), ![img](/a.png).\n"), Str::lit("> > nested *quote*\n>\n> - [x] task\n> - [ ] open\n"), Str::lit("| a | b |\n|:-:|-:|\n| `x \\| y` | 🚀 |\n"), Str::lit("````md\n# literal\n```\n````\n"), Str::lit("[bad](javascript:alert(1)) <https://e.test> <b>tag</b>\n")];
for doc in corpus.iter() {
assert_eq!(&*to_html(doc), &*to_html(doc));
assert_eq!(&*to_ansi(doc, 40), &*to_ansi(doc, 40));
assert!(!has_any_c0_or_c1_escape(&to_ansi(doc, 40)));
}
Ok(())
});
}

#[test]
fn options_plain_defaults_match_to_html_and_vs16_plus_quote_ansi_layout_hold() {
rt::testing::check(|| {
let p: Options = Options::plain();
assert!(!p.unsafe_html && p.heading_ids);
assert_eq!(&*to_html_with("# A\n<b>x</b>", p), &*to_html("# A\n<b>x</b>"));
// VS16 widens U+26A0 to 2 cells in UAX #11 / UTS #51 and stays intact under ans_fit.
let warn: Str = Str::lit("\u{26a0}\u{fe0f}");
assert_eq!(ans_width(&warn), 2);
assert_eq!(&*ans_fit(&warn, 1), "\x1b[0m");
assert_eq!(&*ans_fit(&warn, 2), &*warn);
// Nested ANSI blockquotes stack dimmed bar prefixes.
let nq: Str = to_ansi("> > nested", 40);
assert_eq!(count(&nq, "│"), 2);
assert!(has(&nq, "nested"));
// Unterminated CSI and malformed bare ESC skip safely.
assert_eq!(heme_ansi::sequence_end(b"\x1b", 0), 1);
assert_eq!(heme_ansi::sequence_end(b"\x1bX", 0), 2);
assert_eq!(heme_ansi::sequence_end(b"\x1b[31", 0), 4);
// Uneven columns shrink widest first while preserving narrow columns <= 3.
let uneven: Str = to_ansi("| x | aaaaaaaaaaaaaaaa | bbbbbbbbbbbbbbbb |\n|---|---|---|\n| 1 | c | d |", 24);
let ul = rt::text::lines_views(&uneven);
assert_eq!(ul.len() as u64, 3);
assert!(ans_width(ul[1]) <= 24);
// Empty fenced code block in ANSI does not crash.
let ef: Str = to_ansi("```\n```", 40);
assert!(has(&ef, "\x1b[2m"));
Ok(())
});
}

#[test]
fn ansi_reflects_rule_of_3_emphasis_backtick_pipe_tables_and_plain_image_alt() {
rt::testing::check(|| {
let em: Str = to_ansi("*foo**bar**baz* **foo*bar*baz**", 80);
assert_eq!(&*em, "\x1b[3mfoo\x1b[1mbar\x1b[22mbaz\x1b[23m \x1b[1mfoo\x1b[3mbar\x1b[23mbaz\x1b[22m\n");
let tbl: Str = to_ansi("| `a|b` | c |\n|---|---|\n| 1 | 2 |", 40);
assert!(has(&tbl, "a|b") && has(&tbl, "─┼─") && has(&tbl, "1   │ 2"));
assert_eq!(&*to_ansi("![foo *bar* `baz`](/x.png)", 80), "\x1b[2m[image: foo bar baz]\x1b[22m\n");
Ok(())
});
}

#[test]
fn ansi_suppresses_unsafe_link_schemes_strips_bidi_overrides_and_folds_tabs_in_table_cells() {
rt::testing::check(|| {
assert_eq!(&*to_ansi("[click](javascript:alert(1))", 80), "click\n");
assert_eq!(&*to_ansi("[x](<\x7fjavascript:alert(1)>)", 80), "x\n");
assert_eq!(&*to_ansi("[d](data:text/html,hi)", 80), "d\n");
let bidi: Str = to_ansi("hi \u{202e}evil\u{202c}\u{2066}iso\u{2069}\u{061c}\u{200f} ok", 80);
assert_eq!(&*bidi, "hi eviliso ok\n");
let tab_tbl: Str = to_ansi("| a\tb |\n|---|\n| c |", 40);
assert!(!has(&tab_tbl, "\t"));
let tlines = rt::text::lines_views(&tab_tbl);
assert!(tlines.len() == 3 && ans_width(tlines[0]) == 3 && ans_width(tlines[1]) == 3 && ans_width(tlines[2]) == 3);
Ok(())
});
}

#[test]
fn ansi_strips_u_2028_u_2029_line_separators_and_leaves_neighboring_utf_8_untouched() {
rt::testing::check(|| {
assert_eq!(&*ans_clean_str("a\u{2028}b\u{2029}c".as_bytes()), "abc");
assert_eq!(&*ans_clean_str("\u{2028}\u{2029}".as_bytes()), "");
assert_eq!(&*ans_clean_str("\u{2028}mid\u{2029}".as_bytes()), "mid");
assert_eq!(&*to_ansi("a\u{2028}b\u{2029}c", 80), "abc\n");
assert_eq!(&*to_ansi("# H\u{2028}1", 80), "\x1b[1m\x1b[4mH1\x1b[0m\n");
assert_eq!(&*to_ansi("`c\u{2029}d`", 80), "\x1b[36mcd\x1b[39m\n");
assert_eq!(&*to_ansi("```\ne\u{2028}f\n```", 80), &*to_ansi("```\nef\n```", 80));
assert_eq!(&*to_ansi("[a\u{2028}b](<https://e.test/x\u{2029}y>)", 80), &*to_ansi("[ab](<https://e.test/xy>)", 80));
assert_eq!(&*to_ansi("| a\u{2028}b |\n|---|\n| c\u{2029}d |", 40), &*to_ansi("| ab |\n|---|\n| cd |", 40));
// Neighboring 0xE2 0x80 scalars and same-tail 0xE2 0x82 scalars keep existing behavior:
// U+2026 (ellipsis), U+2027 (hyphenation point), U+202F (NNBSP), U+20A8, U+20A9 stay;
// U+202A..U+202E remain stripped as bidi controls.
let keep: Str = Str::lit("x\u{2026}\u{2027}y\u{202f}z\u{20a8}\u{20a9}!");
assert_eq!(&*ans_clean_str(keep.as_bytes()), &*keep);
assert_eq!(&*to_ansi(&keep, 80), "x\u{2026}\u{2027}y\u{202f}z\u{20a8}\u{20a9}!\n");
assert_eq!(&*ans_clean_str("a\u{202a}b\u{202e}c".as_bytes()), "abc");
// Truncated 0xE2 sequences at end of slice respect i + 2 < n and become U+FFFD.
let mut trunc1: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut trunc1, 0xE2);
let mut o1: Vec<u8> = Vec::with_capacity(1);
ans_push_clean(&mut o1, &trunc1);
assert!(&o1 == b"\xef\xbf\xbd");
let mut trunc2: Bytes = Bytes::with_capacity(2);
rt::push_byte(&mut trunc2, 0xE2);
rt::push_byte(&mut trunc2, 0x80);
let mut o2: Vec<u8> = Vec::with_capacity(2);
ans_push_clean(&mut o2, &trunc2);
assert!(&o2 == b"\xef\xbf\xbd");
Ok(())
});
}

#[test]
fn ans_push_clean_replaces_a_dangling_utf_8_lead_prefix_before_a_control_or_slice_end() {
rt::testing::check(|| {
let mut o: Vec<u8> = Vec::with_capacity(32);
let a: &[u8] = &[0xC2, 0x00, 0x9D];
let b: &[u8] = &[0xD8, 0x00, 0x9C];
let c: &[u8] = &[0xE2, 0x80, 0x00, 0xA8];
let d: &[u8] = &[0xC2, 0x1B, 0x5B, 0x6D, 0x9B];
let e: &[u8] = &[0xC2, 0xA0, 0x00, 0x78];
ans_push_clean(&mut o, a);
ans_push_clean(&mut o, b);
ans_push_clean(&mut o, c);
ans_push_clean(&mut o, d);
ans_push_clean(&mut o, e);
let want: &[u8] = b"\xef\xbf\xbd\x9d\xef\xbf\xbd\x9c\xef\xbf\xbd\xa8\xef\xbf\xbd\x9b\xc2\xa0x";
assert!(&o == want);
let mut oc: Vec<u8> = Vec::with_capacity(16);
ans_push_clean(&mut oc, b"\xc2");
ans_push_clean(&mut oc, b"\x00\x9d");
assert!(&oc == b"\xef\xbf\xbd\x9d");
let s1: &[u8] = b"\xc2[\x00](x:1)\x9b31m";
assert_eq!(&*feed_ansi_bytes(s1, 80, s1.len() as u64), "\u{fffd}\u{fffd}31m\n");
let s2: &[u8] = b"\xe2[\x80\x00\xa8](x:1)";
assert_eq!(&*feed_ansi_bytes(s2, 80, s2.len() as u64), "\u{fffd}\u{fffd}\u{fffd}\n");
let s3: &[u8] = b"\xc2[](x:1)\x9b31m";
assert_eq!(&*feed_ansi_bytes(s3, 80, s3.len() as u64), "\u{fffd}\u{fffd}31m\n");
let valid = "a\u{00a0}\u{2026}b".as_bytes();
assert_eq!(&*feed_ansi_bytes(valid, 80, 1), "a\u{00a0}\u{2026}b\n");
Ok(())
});
}

#[test]
fn deeply_nested_ansi_blockquotes_and_lists_stream_with_bounded_output_and_merged_dim_bars() {
rt::testing::check(|| {
let deep_q: Str = rt::str_concat(&rt::text::repeat("> ", 10000), "x");
// Finishes under 4M steps.
let aq: Str = ansi_within_25m(&deep_q, 80);
assert!((aq.len() as u64) < deep_q.len() as u64 * 12);
assert!(has(&aq, "x"));
// Consecutive nested quote bars share one dim toggle instead of repeating ESC[22m ESC[2m.
let nq: Str = to_ansi("> > hi", 40);
assert_eq!(&*nq, "\x1b[2m│ │ \x1b[22mhi\n");
// Nested combinations: quote inside list, empty quote inside list, table inside quote.
let q_in_l: Str = to_ansi("- > q1\n\n  > q2\n", 40);
assert!(has(&q_in_l, "• ") && count(&q_in_l, "│") == 2 && has(&q_in_l, "q1") && has(&q_in_l, "q2"));
let empty_q_in_l: Str = to_ansi("- >\n\n  after\n", 40);
assert!(has(&empty_q_in_l, "• ") && !has(&empty_q_in_l, "│") && has(&empty_q_in_l, "after"));
let t_in_q: Str = to_ansi("> | a | b |\n> |---|---|\n> | 1 | 2 |\n", 40);
assert_eq!(count(&t_in_q, "│"), 5);
// Deep lists at narrow wrap width stay bounded.
let deep_l: Str = rt::str_concat(&rt::text::repeat("- ", 10000), "x");
let al: Str = to_ansi(&deep_l, 66);
assert!((al.len() as u64) < deep_l.len() as u64 * 8 && has(&al, "x"));
Ok(())
});
}

#[test]
fn ansi_keeps_leading_and_interior_hard_breaks_and_lead_prefixes_in_lists_and_quotes() {
rt::testing::check(|| {
assert_eq!(&*to_ansi("- \\\n  foo", 40), "\x1b[2m• \x1b[22m\n  foo\n");
assert_eq!(&*to_ansi("- \\\n  foo\n- bar", 40), "\x1b[2m• \x1b[22m\n  foo\n\x1b[2m• \x1b[22mbar\n");
assert_eq!(&*to_ansi("1. \\\n   foo", 40), "\x1b[2m1.\x1b[22m \n   foo\n");
assert_eq!(&*to_ansi("- [x] \\\n  foo", 40), "\x1b[2m• \x1b[22m[x] \n      foo\n");
assert_eq!(&*to_ansi("- \\\n  \\\n  foo", 40), "\x1b[2m• \x1b[22m\n\n  foo\n");
assert_eq!(&*to_ansi("- a\\\n  \\\n  b", 40), "\x1b[2m• \x1b[22ma\n\n  b\n");
assert_eq!(&*to_ansi("> \\\n> foo", 40), "\n\x1b[2m│ \x1b[22mfoo\n");
assert_eq!(&*to_ansi("foo\n\n> \\\n> bar\n", 40), "foo\n\n\n\x1b[2m│ \x1b[22mbar\n");
assert_eq!(&*to_ansi("[x]\n\n> \\\n> bar\n", 40), "[x]\n\n\n\x1b[2m│ \x1b[22mbar\n");
assert_eq!(&*to_ansi("- &#32;hello", 5), "\x1b[2m• \x1b[22m hello\n");
assert_eq!(&*to_ansi("- a\n\n  b", 40), "\x1b[2m• \x1b[22ma\n  b\n");
assert_eq!(&*to_ansi("- a\n\n  \\\n  b", 40), "\x1b[2m• \x1b[22ma\n\n  b\n");
assert_eq!(&*to_ansi("> foo\n>\n> bar", 40), "\x1b[2m│ \x1b[22mfoo\n\n\x1b[2m│ \x1b[22mbar\n");
assert_eq!(&*to_ansi("- > \\\n  > foo", 40), "\x1b[2m• \x1b[22m\x1b[2m│ \x1b[22m\n  \x1b[2m│ \x1b[22mfoo\n");
assert_eq!(&*to_ansi("> - \\\n>   foo", 40), "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22m\n\x1b[2m│ \x1b[22m  foo\n");
assert_eq!(&*to_ansi("- \u{2028}", 40), "\x1b[2m• \x1b[22m\n");
assert_eq!(&*to_ansi("- \u{2028}\n\n  after", 40), "\x1b[2m• \x1b[22mafter\n");
assert_eq!(&*to_ansi("> \u{2028}\n", 40), "\n");
Ok(())
});
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SgrState {
pub(crate) bold: bool,
pub(crate) dim: bool,
pub(crate) italic: bool,
pub(crate) underline: bool,
pub(crate) strike: bool,
}

pub(crate) fn sgr_apply(st: &mut SgrState, code: u64) {
match code {
0 => { *st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false }; },
1 => { st.bold = true; },
2 => { st.dim = true; },
3 => { st.italic = true; },
4 => { st.underline = true; },
9 => { st.strike = true; },
22 => {
st.bold = false;
st.dim = false;
},
23 => { st.italic = false; },
24 => { st.underline = false; },
29 => { st.strike = false; },
_ => {},
}
}

pub(crate) fn sgr_at(s: &str, target: u8) -> Option<SgrState> {
let mut st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false };
let mut i: u64 = 0;
while i < s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b == 27 && i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] == b'[' {
let mut j: u64 = i + 2;
let mut code: u64 = 0;
while j < s.len() as u64 {
let c: u8 = s.as_bytes()[j as usize];
if c >= b'0' && c <= b'9' {
code = code * 10 + (c - b'0') as u64;
} else if c == b';' {
sgr_apply(&mut st, code);
code = 0;
} else {
if c == b'm' {
sgr_apply(&mut st, code);
}
j += 1;
break;
}
j += 1;
}
i = j;
continue;
}
if b == target {
return Some(st);
}
i += 1;
}
None
}

#[test]
fn ansi_preserves_outer_attributes_across_inner_emphasis_links_images_and_table_headers() {
rt::testing::check(|| {
let doc: Str = to_ansi("# A **B** C\n\nD", 80);
assert_eq!(&*doc, "\x1b[1m\x1b[4mA B C\x1b[0m\n\nD\n");
assert!(matches!(sgr_at(&doc, b'A'), Some(a) if a.bold && a.underline && !a.italic && !a.dim));
assert!(matches!(sgr_at(&doc, b'B'), Some(b) if b.bold && b.underline && !b.italic && !b.dim));
assert!(matches!(sgr_at(&doc, b'C'), Some(c) if c.bold && c.underline && !c.italic && !c.dim));
assert!(matches!(sgr_at(&doc, b'D'), Some(d) if !d.bold && !d.underline && !d.italic && !d.dim));
// H3 keeps bold without acquiring underline.
let h3: Str = to_ansi("### A **B** C", 80);
assert_eq!(&*h3, "\x1b[1mA B C\x1b[0m\n");
assert!(matches!(sgr_at(&h3, b'C'), Some(c) if c.bold && !c.underline));
// Heading with italic, combined bold+italic, autolink, link URL (dim) and image (dim).
assert_eq!(&*to_ansi("# A *B* C", 80), "\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n");
let h_bi: Str = to_ansi("# A ***B*** C", 80);
assert_eq!(&*h_bi, "\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n");
assert!(matches!(sgr_at(&h_bi, b'B'), Some(b) if b.bold && b.underline && b.italic));
assert!(matches!(sgr_at(&h_bi, b'C'), Some(c) if c.bold && c.underline && !c.italic));
let h_del: Str = to_ansi("# A ~~B~~ C", 80);
assert_eq!(&*h_del, "\x1b[1m\x1b[4mA \x1b[9mB\x1b[29m C\x1b[0m\n");
assert!(matches!(sgr_at(&h_del, b'B'), Some(b) if b.bold && b.underline && b.strike));
assert!(matches!(sgr_at(&h_del, b'C'), Some(c) if c.bold && c.underline && !c.strike));
assert_eq!(&*to_ansi("# A <https://e.test> C", 80), "\x1b[1m\x1b[4mA https://e.test C\x1b[0m\n");
let h_link: Str = to_ansi("# A [go](https://e.test) C", 80);
assert_eq!(&*h_link, "\x1b[1m\x1b[4mA go \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[0m\n");
assert!(matches!(sgr_at(&h_link, b'C'), Some(c) if c.bold && c.underline && !c.dim));
let h_img: Str = to_ansi("# A ![img](/i.png) C", 80);
assert_eq!(&*h_img, "\x1b[1m\x1b[4mA \x1b[2m[image: img]\x1b[22m\x1b[1m C\x1b[0m\n");
assert!(matches!(sgr_at(&h_img, b'C'), Some(c) if c.bold && c.underline && !c.dim));
// Table headers preserve bold while body cells stay unstyled.
let tbl: Str = to_ansi("| A **B** C |\n|---|\n| d |", 40);
assert!(has(&tbl, "\x1b[1mA B C\x1b[22m"));
assert!(matches!(sgr_at(&tbl, b'C'), Some(c) if c.bold && !c.underline));
assert!(matches!(sgr_at(&tbl, b'd'), Some(d) if !d.bold));
// Nested same-attribute emphasis and bold wrapping a link or image keep outer styles.
assert_eq!(&*to_ansi("**A **B** C**", 80), "\x1b[1mA B C\x1b[22m\n");
assert_eq!(&*to_ansi("*A _B_ C*", 80), "\x1b[3mA B C\x1b[23m\n");
let b_link: Str = to_ansi("**A [go](https://e.test) C**", 80);
assert_eq!(&*b_link, "\x1b[1mA \x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[22m\n");
assert!(matches!(sgr_at(&b_link, b'C'), Some(c) if c.bold && !c.underline && !c.dim));
let b_img: Str = to_ansi("**A ![img](/i.png) C**", 80);
assert!(matches!(sgr_at(&b_img, b'C'), Some(c) if c.bold && !c.dim));
// Distinct nested emphasis and italic/heading inside a blockquote stay intact.
assert_eq!(&*to_ansi("***x***", 80), "\x1b[3m\x1b[1mx\x1b[22m\x1b[23m\n");
assert_eq!(&*to_ansi("> *italic*", 80), "\x1b[2m│ \x1b[22m\x1b[3mitalic\x1b[23m\n");
assert_eq!(&*to_ansi("> # A **B** C", 80), "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mA B C\x1b[0m\n");
Ok(())
});
}

#[test]
fn ansi_restores_active_intensity_after_continuation_quote_prefixes() {
rt::testing::check(|| {
let qh: Str = to_ansi("> # AAAAAA **B** C", 6);
assert_eq!(&*qh, "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[0m\n");
assert!(matches!(sgr_at(&qh, b'B'), Some(b) if b.bold && b.underline && !b.dim));
assert!(matches!(sgr_at(&qh, b'C'), Some(c) if c.bold && c.underline && !c.dim));
// Nested strong spans in a wrapped quoted paragraph keep bold across the quote prefix and drop it after.
let qp: Str = to_ansi("> **AAAAAA **B** C** D", 6);
assert_eq!(&*qp, "\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[22m D\n");
assert!(matches!(sgr_at(&qp, b'B'), Some(b) if b.bold && !b.dim));
assert!(matches!(sgr_at(&qp, b'C'), Some(c) if c.bold && !c.dim));
assert!(matches!(sgr_at(&qp, b'D'), Some(d) if !d.bold && !d.dim));
// A list inside a blockquote appends spaces after the quote bar's SGR 22.
let qlh: Str = to_ansi("> - # AAAAAA **B** C", 6);
assert_eq!(count(&qlh, "\n"), 2);
assert!(matches!(sgr_at(&qlh, b'B'), Some(b) if b.bold && b.underline && !b.dim));
assert!(matches!(sgr_at(&qlh, b'C'), Some(c) if c.bold && c.underline && !c.dim));
// Bold that closed before the wrap is not re-enabled on the continuation line.
let qb_end: Str = to_ansi("> **AAAAAA** B", 6);
assert_eq!(&*qb_end, "\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\x1b[22m\n\x1b[2m│ \x1b[22mB\n");
assert!(matches!(sgr_at(&qb_end, b'B'), Some(b) if !b.bold && !b.dim));
// Dim spans (image alt text) also survive a wrapped quote continuation prefix.
let qimg: Str = to_ansi("> ![AAAAAA B](/i.png) C", 10);
assert_eq!(&*qimg, "\x1b[2m│ \x1b[22m\x1b[2m[image:\n\x1b[2m│ \x1b[22m\x1b[2mAAAAAA B]\x1b[22m\n\x1b[2m│ \x1b[22mC\n");
assert!(matches!(sgr_at(&qimg, b'B'), Some(b) if b.dim && !b.bold));
assert!(matches!(sgr_at(&qimg, b'C'), Some(c) if !c.dim && !c.bold));
Ok(())
});
}

#[test]
fn ansi_fast_path_wrap_utf_8_scalar_widths_invalid_utf_8_code_staging_and_streaming_edges() {
rt::testing::check(|| {
// Top-level plain paragraph + markup paragraph streaming matches whole-doc output across odd chunks.
let s31 = rt::text::repeat("x", 31);
let s32 = rt::text::repeat("y", 32);
let s33 = rt::text::repeat("z", 33);
let s128 = rt::text::repeat("q", 128);
let s129 = rt::text::repeat("r", 129);
let doc = rt::text(&[&"# H\n\nPlain ASCII paragraph spanning well beyond thirty-two, sixty-four, and eighty terminal columns cleanly.\n\nSecond *italic* and **bold** and ~~del~~ and `code` paragraph with café 日本語 カタカナ ー Ａ Б € — and e\u{0301} plus 🚀 and © and 한.\n\n```\nshort\n", &s31, &"\n", &s32, &"\n", &s33, &"\n", &s128, &"\n", &s129, &"\n```\n"]);
let whole = to_ansi(&doc, 40);
assert!(has(&whole, "\x1b[3mitalic\x1b[23m") && has(&whole, "\x1b[1mbold\x1b[22m") && has(&whole, "\x1b[36mcode\x1b[39m"));
assert!(has(&whole, &rt::text(&[&"\x1b[2m  short\n  ", &s31, &"\n  ", &s32, &"\n  ", &s33, &"\n  ", &s128, &"\n  ", &s129, &"\n\x1b[22m"])));
let bs = doc.as_bytes();
for &step in [1u64, 3u64, 7u64, 16u64, 31u64, 32u64, 33u64, 64u64].iter() {
let mut r = Renderer::ansi(40, Flavor::Document);
let mut o: Vec<u8> = Vec::with_capacity(0);
let mut i: u64 = 0;
while i < bs.len() as u64 {
let e: u64 = if i + step < bs.len() as u64 {
i + step
} else {
bs.len() as u64
};
r.feed(&bs[i as usize..e as usize], &mut o);
i = e;
}
r.finish_into(&mut o);
assert_eq!(&*rt::vec_::into_str_lossy(o), &*whole);
}
// Embedded CSI, C1 (0xC2 0x9B), bidi controls (U+061C, U+202E), U+2028, and fenced code escapes
// are stripped consistently even when split across chunks.
let dirty = "ok\n\nplain \x1b[31mred\x1b[0m \u{009b}2J a\u{061c}b\u{202e}c\u{2028}d\n\n```\nline\x1b[31m1\n```\n";
let dw = to_ansi(dirty, 80);
assert!(!has(&dw, "\x1b[31m") && !has(&dw, "2J") && !has(&dw, "\u{061c}") && !has(&dw, "\u{202e}") && !has(&dw, "\u{2028}"));
let dbs = dirty.as_bytes();
let mut dr = Renderer::ansi(80, Flavor::Document);
let mut do_: Vec<u8> = Vec::with_capacity(0);
for k in 0u64..dbs.len() as u64 {
dr.feed(&dbs[k as usize..(k + 1) as usize], &mut do_);
}
dr.finish_into(&mut do_);
assert_eq!(&*rt::vec_::into_str_lossy(do_), &*dw);
// Malformed UTF-8 bytes passed to Renderer.feed (lone continuation, overlong 2/3-byte, surrogate,
// 0xFF, truncated 3-byte) are handled without misdecoding or trapping and emit valid U+FFFD.
let bad: [u8; 18] = [0x61, 0x20, 0x80, 0x20, 0xc0, 0xaf, 0x20, 0xe0, 0x82, 0xaf, 0x20, 0xed, 0xa0, 0x80, 0x20, 0xff, 0xe2, 0x80];
let mut br = Renderer::ansi(10, Flavor::Document);
let mut bo: Vec<u8> = Vec::with_capacity(0);
br.feed(&bad, &mut bo);
br.finish_into(&mut bo);
assert!(rt::bytes::is_valid_utf8(&bo));
assert!(has(&rt::vec_::into_str_lossy(bo), "\u{fffd}"));
// ANSI table truncation hits ans_fit_bytes for styled ASCII, CJK width-2, combining marks, and ESC.
let at = "| col1 | col2 |\n|---|---|\n| **abcdefghij** | 日本語テストé\u{0301} |\n";
let ao = to_ansi(at, 20);
assert!(has(&ao, "col1") && has(&ao, "\x1b[0m"));
Ok(())
});
}

pub(crate) fn feed_ansi_bytes(bs: &[u8], width: u64, step: u64) -> Str {
let mut r = Renderer::ansi(width, Flavor::Document);
let mut o: Vec<u8> = Vec::with_capacity(bs.len() + 16);
let mut i: u64 = 0;
while i < bs.len() as u64 {
let e: u64 = if i + step < bs.len() as u64 {
i + step
} else {
bs.len() as u64
};
r.feed(&bs[i as usize..e as usize], &mut o);
i = e;
}
r.finish_into(&mut o);
rt::vec_::into_str_lossy(o)
}

#[test]
fn ansi_code_flush_ordering_replay_eof_blank_fence_bulk_csi_prefix_and_c1_malformed_utf_8() {
rt::testing::check(|| {
// ans_code flushes staged bytes before lines > 128 bytes.
let x129 = rt::text::repeat("x", 129);
let y510 = rt::text::repeat("y", 510);
assert_eq!(&*to_ansi(&rt::text(&[&"```\nshort\n", &x129, &"\n```\n"]), 80), &*rt::text(&[&"\x1b[2m  short\n  ", &x129, &"\n\x1b[22m"]));
assert_eq!(&*to_ansi(&rt::text(&[&"```\n", &x129, &"\n```\n"]), 80), &*rt::text(&[&"\x1b[2m  ", &x129, &"\n\x1b[22m"]));
assert_eq!(&*to_ansi(&rt::text(&[&"```\n", &y510, &"\n```\n"]), 80), &*rt::text(&[&"\x1b[2m  ", &y510, &"\n\x1b[22m"]));
assert_eq!(&*to_ansi(&rt::text(&[&"```\nshort\n", &y510, &"\ntail\n```\n"]), 80), &*rt::text(&[&"\x1b[2m  short\n  ", &y510, &"\n  tail\n\x1b[22m"]));
// ANSI top-level replay only synthesizes a blank line when the scanner consumed one.
let eof_f = "\n\x1b[31m```\nx\n";
let eof_f_bs = eof_f.as_bytes();
assert_eq!(&*to_ansi(eof_f, 80), "\x1b[2m  x\n\x1b[22m");
assert_eq!(&*feed_ansi_bytes(eof_f_bs, 80, eof_f_bs.len() as u64), "\x1b[2m  x\n\x1b[22m");
assert_eq!(&*feed_ansi_bytes(eof_f_bs, 80, 1), "\x1b[2m  x\n\x1b[22m");
let eof_nolf = "\n\x1b[31m```\nx";
let eof_nolf_bs = eof_nolf.as_bytes();
assert_eq!(&*to_ansi(eof_nolf, 80), "\x1b[2m  x\n\x1b[22m");
assert_eq!(&*feed_ansi_bytes(eof_nolf_bs, 80, 1), "\x1b[2m  x\n\x1b[22m");
let eof_blank = "\n\x1b[31m```\nx\n\n";
let eof_blank_bs = eof_blank.as_bytes();
assert_eq!(&*to_ansi(eof_blank, 80), "\x1b[2m  x\n  \n\x1b[22m");
assert_eq!(&*feed_ansi_bytes(eof_blank_bs, 80, eof_blank_bs.len() as u64), "\x1b[2m  x\n  \n\x1b[22m");
assert_eq!(&*feed_ansi_bytes(eof_blank_bs, 80, 1), "\x1b[2m  x\n  \n\x1b[22m");
// feed_fence_bulk commits the full clean prefix before a trailing CSI line in one call.
let clean220 = rt::text::repeat("x\n", 220);
let fcsi = rt::text(&[&"```\n", &clean220, &"\x1b[31mred\x1b[0m\n\x1b[32m```\n"]);
let fcsi_bs = fcsi.as_bytes();
let fcsi_exp = rt::text(&[&"\x1b[2m", &rt::text::repeat("  x\n", 220), &"  red\n\x1b[22m"]);
assert_eq!(&*to_ansi(&fcsi, 80), &*fcsi_exp);
assert_eq!(&*feed_ansi_bytes(fcsi_bs, 80, fcsi_bs.len() as u64), &*fcsi_exp);
assert_eq!(&*feed_ansi_bytes(fcsi_bs, 80, 7), &*fcsi_exp);
let mut rr = Renderer::ansi(80, Flavor::Document);
let mut ro: Vec<u8> = Vec::with_capacity(0);
rr.feed(&fcsi_bs[..4], &mut ro);
let mut lb: u64 = 0;
let mut lm: u64 = 0;
let mut la: u64 = 6;
assert_eq!(feed_fence_bulk(&mut rr, fcsi_bs, 4, 5, 96, heme_ansi::find_control(fcsi_bs, 4, fcsi_bs.len() as u64), &mut lb, &mut lm, &mut la), 444);
assert!(lm == 0 && la == 444);
// Malformed UTF-8 around stripped NULs replaces dangling lead prefixes with U+FFFD.
let lead5 = "\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}";
let c1a: [u8; 11] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff];
assert_eq!(&*feed_ansi_bytes(&c1a, 2, c1a.len() as u64), &*rt::text(&[&lead5, &"a\nb\u{fffd}\n"]));
let c1b: [u8; 13] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 32, 99, 0xff];
assert_eq!(&*feed_ansi_bytes(&c1b, 2, c1b.len() as u64), &*rt::text(&[&lead5, &"a\nb\nc\u{fffd}\n"]));
let c1c: [u8; 10] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98];
assert_eq!(&*feed_ansi_bytes(&c1c, 2, c1c.len() as u64), &*rt::text(&[&lead5, &"a\nb\n"]));
let c1d: [u8; 15] = [120, 32, 121, 32, 0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff];
assert_eq!(&*feed_ansi_bytes(&c1d, 2, c1d.len() as u64), &*rt::text(&[&"x\ny\n", &lead5, &"a\nb\u{fffd}\n"]));
Ok(())
});
}

#[test]
fn ansi_wave_2_link_staging_wrap_prefix_fence_mask_reuse_and_control_frontiers() {
rt::testing::check(|| {
// Link staging across exact URL lengths 14, 31, 32, 33, 64, 128, 191, 192, 193, 200
// (13-byte "https://e.co/" prefix), plus bold intensity restore and #frag.
let lens: [u64; 10] = [1, 18, 19, 20, 51, 115, 178, 179, 180, 187];
for &k in lens.iter() {
let url = rt::text(&[&"https://e.co/", &rt::text::repeat("a", k)]);
assert_eq!(url.len() as u64, 13 + k);
assert_eq!(&*to_ansi(&rt::text(&[&"[go](", &url, &")"]), 1000), &*rt::text(&[&"\x1b[4mgo\x1b[24m \x1b[2m", &url, &"\x1b[22m\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"**[go](", &url, &")**"]), 1000), &*rt::text(&[&"\x1b[1m\x1b[4mgo\x1b[24m \x1b[2m", &url, &"\x1b[22m\x1b[1m\x1b[22m\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"[", &url, &"](", &url, &")"]), 1000), &*rt::text(&[&"\x1b[4m", &url, &"\x1b[24m\n"]));
}
// Label > 128B triggers stage_flush_put before .Close; lbl120 (staged, bp=124) + url140 (need=155) triggers .Close bp + need > 256 flush.
let lbl180 = rt::text::repeat("x", 180);
let url100 = rt::text(&[&"https://e.co/", &rt::text::repeat("a", 87)]);
assert_eq!(&*to_ansi(&rt::text(&[&"[", &lbl180, &"](", &url100, &")"]), 1000), &*rt::text(&[&"\x1b[4m", &lbl180, &"\x1b[24m \x1b[2m", &url100, &"\x1b[22m\n"]));
let lbl120 = rt::text::repeat("x", 120);
let url140 = rt::text(&[&"https://e.co/", &rt::text::repeat("a", 127)]);
assert!(lbl120.len() == 120 && url140.len() == 140);
assert_eq!(&*to_ansi(&rt::text(&[&"[", &lbl120, &"](", &url140, &")"]), 1000), &*rt::text(&[&"\x1b[4m", &lbl120, &"\x1b[24m \x1b[2m", &url140, &"\x1b[22m\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"**[", &lbl120, &"](", &url140, &")**"]), 1000), &*rt::text(&[&"\x1b[1m\x1b[4m", &lbl120, &"\x1b[24m \x1b[2m", &url140, &"\x1b[22m\x1b[1m\x1b[22m\n"]));
assert_eq!(&*to_ansi("[go](#top) [](https://e.co/a) [go](javascript:1)", 1000), "\x1b[4mgo\x1b[24m \x1b[4m\x1b[24m \x1b[2mhttps://e.co/a\x1b[22m go\n");
// Mid-link flush (label > 256B pushes start < out_len) still compares label == url accurately.
let long_lbl = rt::text(&[&"https://e.co/", &rt::text::repeat("b", 270)]);
assert_eq!(&*to_ansi(&rt::text(&[&"[", &long_lbl, &"](", &long_lbl, &")"]), 1000), &*rt::text(&[&"\x1b[4m", &long_lbl, &"\x1b[24m\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"[", &long_lbl, &"](https://e.co/x)"]), 1000), &*rt::text(&[&"\x1b[4m", &long_lbl, &"\x1b[24m \x1b[2mhttps://e.co/x\x1b[22m\n"]));
// URL containing bidi override or valid/malformed UTF-8 matches lossy fallback identically.
let bidi_url: Str = Str::lit("[go](https://e.co/a\u{202e}b)");
assert_eq!(&*to_ansi(&bidi_url, 1000), "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/ab\x1b[22m\n");
assert_eq!(&*to_ansi("[go](https://e.co/café)", 1000), "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/café\x1b[22m\n");
let bad_u1: [u8; 10] = [91, 97, 0xef, 0xbf, 0xbd, 93, 40, 97, 0xff, 41];
assert_eq!(&*feed_ansi_bytes(&bad_u1, 80, bad_u1.len() as u64), "\x1b[4ma\u{fffd}\x1b[24m\n");
let bad_u2: [u8; 8] = [91, 97, 0xff, 93, 40, 97, 0xff, 41];
assert_eq!(&*feed_ansi_bytes(&bad_u2, 80, bad_u2.len() as u64), "\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n");
let bad_u3: [u8; 9] = [91, 97, 0xff, 93, 40, 97, 0xff, 0x07, 41];
assert_eq!(&*feed_ansi_bytes(&bad_u3, 80, bad_u3.len() as u64), "[a\u{fffd}](a\u{fffd})\n");
let bad_u4: [u8; 11] = [91, 97, 0xff, 93, 40, 97, 0xff, 0xe2, 0x80, 0xae, 41];
assert_eq!(&*feed_ansi_bytes(&bad_u4, 80, bad_u4.len() as u64), "\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n");
// Code span staging across 32/33/128/129-byte boundaries.
for &cl in [32u64, 33u64, 128u64, 129u64].iter() {
let code = rt::text::repeat("c", cl);
assert_eq!(&*to_ansi(&rt::text(&[&"\x60", &code, &"\x60"]), 1000), &*rt::text(&[&"\x1b[36m", &code, &"\x1b[39m\n"]));
}
// Direct prefixed ASCII wrap (nested width 38) vs fallback on overlong word, post-wrap hard break/non-ASCII, and quote bar.
let item = "- alpha bravo charlie delta echo foxtrot golf hotel india";
let item_bs = item.as_bytes();
assert_eq!(&*to_ansi(item, 40), "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel india\n");
assert_eq!(&*feed_ansi_bytes(item_bs, 40, 7), &*to_ansi(item, 40));
let w46 = rt::text::repeat("w", 46);
assert_eq!(&*to_ansi(&rt::text(&[&"- ", &w46]), 40), &*rt::text(&[&"\x1b[2m• \x1b[22m", &w46, &"\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"- ", &w46, &" tail"]), 40), &*rt::text(&[&"\x1b[2m• \x1b[22m", &w46, &"\n  tail\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"- hi ", &w46, &" tail"]), 40), &*rt::text(&[&"\x1b[2m• \x1b[22mhi\n  ", &w46, &"\n  tail\n"]));
// Short item with hard break (<= 38 cols) and long item wrapping cleanly before embedded '\n' or 'café' (rollback + unmutated ctx).
assert_eq!(&*to_ansi("- alpha  \n  bravo charlie delta", 40), "\x1b[2m• \x1b[22malpha\n  bravo charlie delta\n");
let item_hb = "- alpha bravo charlie delta echo foxtrot golf hotel  \n  india juliet kilo";
let item_hb_bs = item_hb.as_bytes();
assert_eq!(&*to_ansi(item_hb, 40), "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel\n  india juliet kilo\n");
assert_eq!(&*feed_ansi_bytes(item_hb_bs, 40, 7), &*to_ansi(item_hb, 40));
assert_eq!(&*to_ansi("- alpha café charlie delta echo golf hotel india", 40), "\x1b[2m• \x1b[22malpha café charlie delta echo golf\n  hotel india\n");
let item_u = "- alpha bravo charlie delta echo foxtrot golf hotel café india";
let item_u_bs = item_u.as_bytes();
assert_eq!(&*to_ansi(item_u, 40), "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel café india\n");
assert_eq!(&*feed_ansi_bytes(item_u_bs, 40, 7), &*to_ansi(item_u, 40));
let qbold = "> **alpha bravo charlie delta echo foxtrot golf hotel**";
assert_eq!(&*to_ansi(qbold, 40), "\x1b[2m│ \x1b[22m\x1b[1malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m\x1b[1mfoxtrot golf hotel\x1b[22m\n");
let qitem = "> - alpha bravo charlie delta echo foxtrot golf hotel india";
let qitem_bs = qitem.as_bytes();
assert_eq!(&*to_ansi(qitem, 40), "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m  foxtrot golf hotel india\n");
assert_eq!(&*feed_ansi_bytes(qitem_bs, 40, 7), &*to_ansi(qitem, 40));
// Control-byte frontier advances across alternating clean, CSI, and fenced lines.
let mix = "line1\n\x1b[31mred\x1b[0m\nline3\n\x60\x60\x60\na\nb\nc\n\x1b[32md\x1b[0m\n\x60\x60\x60\n\nend\x1b[33m!\x1b[0m\n";
let mix_bs = mix.as_bytes();
assert_eq!(&*feed_ansi_bytes(mix_bs, 80, mix_bs.len() as u64), &*feed_ansi_bytes(mix_bs, 80, 5));
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct ListMarkerCase {
pub(crate) label: &'static str,
pub(crate) marker: &'static str,
pub(crate) indent: u64,
}

pub(crate) const LIST_MARKER_CASES: [ListMarkerCase; 9] = [ListMarkerCase { label: "bullet", marker: "- ", indent: 2 }, ListMarkerCase { label: "ordered-1", marker: "1. ", indent: 3 }, ListMarkerCase { label: "ordered-10", marker: "10. ", indent: 4 }, ListMarkerCase { label: "ordered-100", marker: "100. ", indent: 5 }, ListMarkerCase { label: "task-checked", marker: "- [x] ", indent: 6 }, ListMarkerCase { label: "task-unchecked", marker: "- [ ] ", indent: 6 }, ListMarkerCase { label: "ordered-task-1", marker: "1. [x] ", indent: 7 }, ListMarkerCase { label: "ordered-task-10", marker: "10. [x] ", indent: 8 }, ListMarkerCase { label: "ordered-task-max", marker: "999999999. [x] ", indent: 15 }];

pub(crate) fn render_ansi_flavor(src: &str, width: u64, flavor: Flavor) -> Str {
let mut r = Renderer::ansi(width, flavor);
let mut o: Vec<u8> = Vec::with_capacity(src.len() + 16);
r.feed(src.as_bytes(), &mut o);
r.finish_into(&mut o);
rt::vec_::into_str_lossy(o)
}

pub(crate) fn strip_ansi_text(s: &str) -> Str {
let mut pending: heme_ansi::Pending = heme_ansi::Pending::None;
let mut dst = Bytes::with_capacity(s.len());
heme_ansi::strip_into(s.as_bytes(), &mut pending, heme_ansi::Strip::All, &mut dst);
rt::bytes::bytes_::into_str_lossy(dst)
}

pub(crate) fn is_renderer_sgr_code(code: u64) -> bool {
code == 0 || code == 1 || code == 2 || code == 3 || code == 4 || code == 9 || code == 22 || code == 23 || code == 24 || code == 29 || code == 36 || code == 39
}

pub(crate) fn assert_sgr_clean_and_balanced(label: &str, s: &str) {
assert!(!has_any_c0_or_c1_escape(s), "{}", rt::text(&[&label, &": stray C0/C1 control byte"]));
let mut st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false };
let mut cyan = false;
let n = s.len() as u64;
let mut i: u64 = 0;
while i < n {
if s.as_bytes()[i as usize] != 27 {
i += 1;
continue;
}
if i + 2 >= n || s.as_bytes()[(i + 1) as usize] != b'[' {
assert!(false, "{}", rt::text(&[&label, &": non-CSI ESC at byte ", &i]));
return;
}
let mut j = i + 2;
let mut code: u64 = 0;
let mut digits: u64 = 0;
let mut closed = false;
while j < n {
let c = s.as_bytes()[j as usize];
if c >= b'0' && c <= b'9' && digits < 3 {
code = code * 10 + (c - b'0') as u64;
digits += 1;
j += 1;
} else if (c == b';' || c == b'm') && digits > 0 && is_renderer_sgr_code(code) {
sgr_apply(&mut st, code);
if code == 36 {
cyan = true;
} else if code == 0 || code == 39 {
cyan = false;
}
j += 1;
if c == b'm' {
closed = true;
break;
}
code = 0;
digits = 0;
} else {
break;
}
}
if !closed {
assert!(false, "{}", rt::text(&[&label, &": invalid or non-renderer SGR ESC at byte ", &i]));
return;
}
i = j;
}
let balanced = !st.bold && !st.dim && !st.italic && !st.underline && !st.strike && !cyan;
assert!(balanced, "{}", rt::text(&[&label, &": unclosed SGR attribute at EOF"]));
}

pub(crate) fn assert_plain_lines_within(label: &str, plain: &str, max_width: u64) {
let lines = rt::text::lines_views(plain);
for index in 0..lines.len() as u64 {
let line_width = ans_width(lines[index as usize]);
assert!(line_width <= max_width, "{}", rt::text(&[&label, &" line[", &index, &"] width ", &line_width, &" > ", &max_width, &": ", &lines[index as usize]]));
}
}

pub(crate) fn assert_continuation_prefix(label: &str, plain: &str, start_line: u64, prefix: &str) {
let lines = rt::text::lines_views(plain);
assert!(lines.len() as u64 > start_line, "{}", rt::text(&[&label, &": expected > ", &start_line, &" lines"]));
let over = rt::text(&[&prefix, &" "]);
for index in start_line..lines.len() as u64 {
let line = lines[index as usize];
assert!(rt::text::starts_with(line, prefix), "{}", rt::text(&[&label, &" line[", &index, &"] missing prefix '", &prefix, &"': '", &line, &"'"]));
assert!(!rt::text::starts_with(line, &over), "{}", rt::text(&[&label, &" line[", &index, &"] over-indented past '", &prefix, &"': '", &line, &"'"]));
}
}

pub(crate) fn visible_column_of(line: &str, needle: &str) -> Result<u64, NotFound> {
let offset = rt::text::find(line, needle)?;
let bytes = line.as_bytes();
Ok(ans_width_bytes(&bytes[..offset as usize]))
}

/// Zero-allocation when `ctx.cont` has spare capacity for the indent and `ctx.lead` fits the
/// marker (after existing `ctx.lead` when `ctx.at_first`, or a copy of `ctx.cont` otherwise).
pub(crate) fn ans_item_no_alloc(ctx: &mut AnsCtx, number: Option<u64>, task: TaskState) -> u64 {
let _budget = AllocBudget::new(0);
ans_item(ctx, number, task)
}

#[test]
fn ansi_list_items_wrap_within_requested_width_and_align_continuations_to_marker_width() {
rt::testing::check(|| {
let body = "alpha bravo charlie delta echo foxtrot golf hotel india";
for entry in LIST_MARKER_CASES.iter() {
let source = rt::text(&[&entry.marker, &body]);
let rendered = to_ansi(&source, 40);
assert_sgr_clean_and_balanced(entry.label, &rendered);
rt::assert_text(&rt::text(&[&entry.label, &"-stream"]), &feed_ansi_bytes(source.as_bytes(), 40, 7), &rendered);
let plain = strip_ansi_text(&rendered);
assert_plain_lines_within(entry.label, &plain, 40);
assert_continuation_prefix(entry.label, &plain, 1, &rt::text::repeat(" ", entry.indent));
}
let gfm_task = rt::text(&[&"10. [x] ", &body]);
rt::assert_text(&"gfm-parity", &render_ansi_flavor(&gfm_task, 40, Flavor::Gfm), &to_ansi(&gfm_task, 40));
rt::assert_text(&"nested-list", &to_ansi("1. outer\n   - inner\n2. next", 40), &"\x1b[2m1.\x1b[22m outer\n   \x1b[2m• \x1b[22minner\n\x1b[2m2.\x1b[22m next\n");
// Exact 38-column body exercises the `bs.len <= width` fast path when width drops below 38.
let body_38 = "alpha bravo charlie delta echo foxtrot";
assert_eq!(body_38.len() as u64, 38);
let boundary_ordered = strip_ansi_text(&to_ansi(&rt::text(&[&"10. ", &body_38]), 40));
assert_plain_lines_within("boundary-10", &boundary_ordered, 40);
assert_continuation_prefix("boundary-10", &boundary_ordered, 1, "    ");
let boundary_task = strip_ansi_text(&to_ansi(&rt::text(&[&"- [x] ", &body_38]), 40));
assert_plain_lines_within("boundary-task", &boundary_task, 40);
assert_continuation_prefix("boundary-task", &boundary_task, 1, "      ");
// Nested ordered lists and mixed blockquote/list prefixes keep width and bar alignment.
let nested_same = strip_ansi_text(&to_ansi(&rt::text(&[&"1. 1. ", &body]), 40));
assert_plain_lines_within("nested-same", &nested_same, 40);
assert_continuation_prefix("nested-same", &nested_same, 1, "      ");
let nested_next = strip_ansi_text(&to_ansi(&rt::text(&[&"1. outer\n   1. ", &body]), 40));
assert_plain_lines_within("nested-next", &nested_next, 40);
let nested_next_lines = rt::text::lines_views(&nested_next);
assert!(nested_next_lines.len() >= 3);
assert!(rt::text::starts_with(nested_next_lines[1], "   1. "));
assert_continuation_prefix("nested-next", &nested_next, 2, "      ");
let quote_task = strip_ansi_text(&to_ansi(&rt::text(&[&"> - [x] ", &body]), 40));
assert_plain_lines_within("quote-task", &quote_task, 40);
assert_continuation_prefix("quote-task", &quote_task, 1, "│       ");
let quote_ordered_task = strip_ansi_text(&to_ansi(&rt::text(&[&"> 100. [x] ", &body]), 40));
assert_plain_lines_within("quote-ordered-task", &quote_ordered_task, 40);
assert_continuation_prefix("quote-ordered-task", &quote_ordered_task, 1, "│          ");
let ordered_quote = strip_ansi_text(&to_ansi(&rt::text(&[&"100. > ", &body]), 40));
assert_plain_lines_within("ordered-quote", &ordered_quote, 40);
let ordered_quote_lines = rt::text::lines_views(&ordered_quote);
assert!(ordered_quote_lines.len() >= 2);
assert_eq!(visible_column_of(ordered_quote_lines[0], "│")?, 5);
assert_continuation_prefix("ordered-quote", &ordered_quote, 1, "     │ ");
// Headings, thematic breaks, fenced code blocks, and loose multi-paragraph items.
let heading_rendered = to_ansi(&rt::text(&[&"1. # ", &body]), 40);
assert_sgr_clean_and_balanced("ordered-heading", &heading_rendered);
let heading_plain = strip_ansi_text(&heading_rendered);
assert_plain_lines_within("ordered-heading", &heading_plain, 40);
assert_continuation_prefix("ordered-heading", &heading_plain, 1, "   ");
let rule_1 = strip_ansi_text(&to_ansi("1. ---", 40));
let rule_1_lines = rt::text::lines_views(&rule_1);
assert_eq!(rule_1_lines.len() as u64, 1);
assert_eq!(ans_width(rule_1_lines[0]), 40);
let rule_10 = strip_ansi_text(&to_ansi("10. ---", 40));
let rule_10_lines = rt::text::lines_views(&rule_10);
assert_eq!(rule_10_lines.len() as u64, 1);
assert_eq!(ans_width(rule_10_lines[0]), 40);
rt::assert_text(&"ordered-code", &to_ansi("1. ```\n   x\n   y\n   ```", 40), &"\x1b[2m1.\x1b[22m \x1b[2m  x\x1b[22m\n   \x1b[2m  y\x1b[22m\n");
let loose_10 = strip_ansi_text(&to_ansi(&rt::text(&[&"10. ", &body, &"\n\n    ", &body]), 40));
assert_plain_lines_within("loose-10", &loose_10, 40);
assert_continuation_prefix("loose-10", &loose_10, 1, "    ");
// Tables inside ordered list items fit within 40 columns and align header, rule, and body.
let table_head = "| header_alpha_beta | header_gamma_delta |";
let table_body = "| value_one_two_three | value_four_five_six |";
let table_1_source = rt::text(&[&"1. ", &table_head, &"\n   |---|---|\n   ", &table_body, &"\n"]);
let table_1 = strip_ansi_text(&to_ansi(&table_1_source, 40));
assert_plain_lines_within("table-1", &table_1, 40);
let table_1_lines = rt::text::lines_views(&table_1);
assert_eq!(table_1_lines.len() as u64, 3);
let table_1_column = visible_column_of(table_1_lines[0], "│")?;
assert_eq!(visible_column_of(table_1_lines[1], "┼")?, table_1_column);
assert_eq!(visible_column_of(table_1_lines[2], "│")?, table_1_column);
let table_10_source = rt::text(&[&"10. ", &table_head, &"\n    |---|---|\n    ", &table_body, &"\n"]);
let table_10 = strip_ansi_text(&to_ansi(&table_10_source, 40));
assert_plain_lines_within("table-10", &table_10, 40);
let table_10_lines = rt::text::lines_views(&table_10);
assert_eq!(table_10_lines.len() as u64, 3);
let table_10_column = visible_column_of(table_10_lines[0], "│")?;
assert_eq!(visible_column_of(table_10_lines[1], "┼")?, table_10_column);
assert_eq!(visible_column_of(table_10_lines[2], "│")?, table_10_column);
// Styled inline SGR spans and wide CJK text inside a task item stay within 40 columns.
let styled_rendered = to_ansi("- [x] **aaaa** bbbb *cccc* dddd **eeee** ffff *gggg* hhhh iiii", 40);
assert_sgr_clean_and_balanced("task-styled", &styled_rendered);
let styled_plain = strip_ansi_text(&styled_rendered);
assert_plain_lines_within("task-styled", &styled_plain, 40);
assert_continuation_prefix("task-styled", &styled_plain, 1, "      ");
let cjk_rendered = to_ansi("- [x] 日本語 テスト 文字列 折り返し 確認用 サンプル データ", 40);
assert_sgr_clean_and_balanced("task-cjk", &cjk_rendered);
let cjk_plain = strip_ansi_text(&cjk_rendered);
assert_plain_lines_within("task-cjk", &cjk_plain, 40);
assert_continuation_prefix("task-cjk", &cjk_plain, 1, "      ");
// For width >= MIN_NEST_WIDTH, steps >= width - MIN_NEST_WIDTH clamp without u64 underflow.
assert_eq!(ans_nest_width(20, 26), 20);
assert_eq!(ans_nest_width(21, 26), 20);
assert_eq!(ans_nest_width(21, u64::MAX), 20);
assert_eq!(ans_nest_width(u64::MAX, u64::MAX), 20);
// ans_item returns visible marker width and pads cont without allocating when pre-reserved.
let mut ctx = ans_ctx_new();
bytes_reserve(&mut ctx.lead, 64);
bytes_reserve(&mut ctx.cont, 64);
assert_eq!(ans_item_no_alloc(&mut ctx, Some(7), TaskState::Checked), 7);
assert!(&ctx.lead == b"\x1b[2m7.\x1b[22m [x] ");
assert!(&ctx.cont == b"       ");
let mut max_item = ans_ctx_new();
bytes_reserve(&mut max_item.lead, 64);
bytes_reserve(&mut max_item.cont, 64);
assert_eq!(ans_item_no_alloc(&mut max_item, Some(u64::MAX), TaskState::Checked), 26);
assert_eq!(max_item.cont.len() as u64, 26);
Ok(())
});
}

#[test]
fn ansi_wraps_unspaced_cjk_and_wide_graphemes_without_splitting_escapes_or_clusters() {
rt::testing::check(|| {
let jp = "\u{65e5}\u{672c}\u{8a9e}";
let six = "\u{65e5}\u{672c}\u{8a9e}\u{30c6}\u{30b9}\u{30c8}";
assert_eq!(&*to_ansi(six, 6), "\u{65e5}\u{672c}\u{8a9e}\n\u{30c6}\u{30b9}\u{30c8}\n");
assert_eq!(&*to_ansi(six, 12), &*rt::text(&[&six, &"\n"]));
assert_eq!(&*to_ansi(jp, 5), "\u{65e5}\u{672c}\n\u{8a9e}\n");
assert_eq!(&*to_ansi(jp, 2), "\u{65e5}\n\u{672c}\n\u{8a9e}\n");
assert_eq!(&*to_ansi(jp, 1), "\u{65e5}\n\u{672c}\n\u{8a9e}\n");
// Slow-tail scripts: Hangul, CJK Ext B, combining dakuten, VS16, and ZWJ emoji.
assert_eq!(&*to_ansi("\u{d55c}\u{ae00}\u{d14c}", 4), "\u{d55c}\u{ae00}\n\u{d14c}\n");
assert_eq!(&*to_ansi("\u{20000}\u{20000}\u{20000}", 4), "\u{20000}\u{20000}\n\u{20000}\n");
let ga = "\u{304b}\u{3099}";
assert_eq!(&*ans_wrap(&rt::text(&[&ga, &ga, &ga]), 4), &*rt::text(&[&ga, &ga, &"\n", &ga]));
assert_eq!(&*ans_wrap(&rt::text(&[&ga, &ga]), 1), &*rt::text(&[&ga, &"\n", &ga]));
let fam = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
assert_eq!(&*ans_wrap(&rt::text(&[&fam, &fam]), 2), &*rt::text(&[&fam, &"\n", &fam]));
assert_eq!(&*ans_wrap("#\u{fe0f}#\u{fe0f}", 2), "#\u{fe0f}\n#\u{fe0f}");
// Fast-to-slow handoff and mixed ASCII + CJK boundaries; narrow words stay intact.
assert_eq!(&*ans_wrap("\u{65e5}\u{672c}\u{d55c}", 4), "\u{65e5}\u{672c}\n\u{d55c}");
assert_eq!(&*ans_wrap("\u{65e5}\u{672c}e\u{0301}", 4), "\u{65e5}\u{672c}\ne\u{0301}");
assert_eq!(&*ans_wrap(&rt::text(&[&"abcd", &jp]), 5), "abcd\n\u{65e5}\u{672c}\n\u{8a9e}");
assert_eq!(&*ans_wrap(&rt::text(&[&jp, &"abc"]), 6), &*rt::text(&[&jp, &"\nabc"]));
assert_eq!(&*ans_wrap("a \u{65e5}bcdef", 4), "a\n\u{65e5}\nbcdef");
assert_eq!(&*ans_wrap("\u{65e5}ab\u{d55c}", 3), "\u{65e5}\nab\n\u{d55c}");
assert_eq!(&*ans_wrap("\u{65e5}caf\u{00e9}", 5), "\u{65e5}\ncaf\u{00e9}");
assert_eq!(&*ans_wrap("\u{65e5}a\x1b[1mb\x1b[22m", 3), "\u{65e5}\na\x1b[1mb\x1b[22m");
assert_eq!(&*ans_wrap("\x1b[1m\u{65e5}\x1b[22mab", 3), "\x1b[1m\u{65e5}\x1b[22m\nab");
assert_eq!(&*ans_wrap("\u{65e5}a\u{672c}", 3), "\u{65e5}a\n\u{672c}");
assert_eq!(&*ans_wrap("caf\u{00e9}ab", 4), "caf\u{00e9}ab");
assert_eq!(&*to_ansi("abcdefghij", 4), "abcdefghij\n");
// Inline styles, code spans, blockquotes, and OSC 8 hyperlinks stay intact.
assert_eq!(&*to_ansi(&rt::text(&[&"**", &jp, &"**"]), 4), "\x1b[1m\u{65e5}\u{672c}\n\u{8a9e}\x1b[22m\n");
assert_eq!(&*to_ansi(&rt::text(&[&"`", &jp, &"`"]), 4), "\x1b[36m\u{65e5}\u{672c}\n\u{8a9e}\x1b[39m\n");
let quoted = to_ansi(&rt::text(&[&"> **", &jp, &"**"]), 4);
assert_sgr_clean_and_balanced("quote-cjk", &quoted);
assert_eq!(count(&quoted, "\n"), 2);
let osc_open = "\x1b]8;;https://example.test/\u{65e5}\x1b\\";
let osc_close = "\x1b]8;;\x1b\\";
assert_eq!(&*ans_wrap(&rt::text(&[&osc_open, &jp, &osc_close]), 4), &*rt::text(&[&osc_open, &"\u{65e5}\u{672c}\n\u{8a9e}", &osc_close]));
// Streaming Renderer.ansi matches to_ansi across 1-byte chunks.
let mut r = Renderer::ansi(6, Flavor::Document);
let mut out: Vec<u8> = Vec::with_capacity(0);
let raw = six.as_bytes();
for idx in 0..raw.len() as u64 {
r.feed(&raw[idx as usize..(idx + 1) as usize], &mut out);
}
r.finish_into(&mut out);
assert_eq!(&*rt::vec_::into_str_lossy(out), &*to_ansi(six, 6));
Ok(())
});
}
