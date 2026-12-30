//! `pkg/md/md_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_block::*;
#[allow(unused_imports)]
use crate::tests_gfm::*;
#[allow(unused_imports)]
use crate::tests_inline::*;
#[allow(unused_imports)]
use crate::tests_raw::*;
#[allow(unused_imports)]
use crate::tests_reference::*;
#[allow(unused_imports)]
use crate::tests_render_ansi::*;

pub fn has(s: &str, needle: &str) -> bool {
s.contains(needle)
}

pub fn count(s: &str, needle: &str) -> u64 {
rt::text::count(s, needle)
}

// Shared private step-budget wrappers across `namespace md` tests (25M for <= 8M-step cases,
// 60M for <= 20M-step cases, 100M for the 15k autolink flood, 300M for 200k bare ampersands).
// Each tier sits well below quadratic step counts (e.g. 8k links -> ~32M pairs, 15k autolinks
// -> ~112M pairs, 200k ampersands -> ~20B pairs) while leaving >= 2x linear headroom.
pub(crate) fn html_within_25m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(25_000_000);
to_html(s)
}

pub(crate) fn html_within_60m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(60_000_000);
to_html(s)
}

pub(crate) fn html_within_100m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(100_000_000);
to_html(s)
}

pub(crate) fn html_within_300m(s: &str) -> Str {
let _steps = rt::steps::StepBudget::new(300_000_000);
to_html(s)
}

pub(crate) fn ansi_within_25m(s: &str, width: u64) -> Str {
let _steps = rt::steps::StepBudget::new(25_000_000);
to_ansi(s, width)
}

#[test]
fn a_paragraph_escapes_text_and_closes() {
rt::testing::check(|| {
assert_eq!(&*to_html("a < b & c"), "<p>a &lt; b &amp; c</p>\n");
assert_eq!(&*to_html("a \"quoted\" 'x'"), "<p>a &quot;quoted&quot; &#39;x&#39;</p>\n");
Ok(())
});
}

#[test]
fn atx_headings_carry_a_slug_id_and_drop_closing_hashes() {
rt::testing::check(|| {
assert_eq!(&*to_html("# Hello, World ##"), "<h1 id=\"hello-world\">Hello, World</h1>\n");
assert_eq!(&*to_html("###### six"), "<h6 id=\"six\">six</h6>\n");
assert!(!has(&to_html("#"), "id="));
Ok(())
});
}

#[test]
fn heading_ids_are_optional() {
rt::testing::check(|| {
let plain: Options = Options { heading_ids: false, flavor: Flavor::Document, unsafe_html: false };
assert_eq!(&*to_html_with("# Hi", plain), "<h1>Hi</h1>\n");
Ok(())
});
}

#[test]
fn a_setext_underline_makes_the_paragraph_above_it_a_heading() {
rt::testing::check(|| {
assert_eq!(&*to_html("Title\n====="), "<h1 id=\"title\">Title</h1>\n");
assert_eq!(&*to_html("Sub\n---"), "<h2 id=\"sub\">Sub</h2>\n");
Ok(())
});
}

#[test]
fn a_thematic_break_is_an_hr_for_each_of_the_three_markers() {
rt::testing::check(|| {
assert_eq!(&*to_html("---"), "<hr>\n");
assert_eq!(&*to_html("* * *"), "<hr>\n");
assert_eq!(&*to_html("_ _ _"), "<hr>\n");
assert!(!has(&to_html("--"), "<hr>"));
Ok(())
});
}

#[test]
fn a_fenced_block_keeps_its_language_and_its_text_escaped() {
rt::testing::check(|| {
assert_eq!(&*to_html("~~~rust\nfn main() { 1 < 2 }\n~~~"), "<pre><code class=\"language-rust\">fn main() { 1 &lt; 2 }</code></pre>\n");
assert_eq!(&*to_html("~~~~\n~~~\n~~~~"), "<pre><code>~~~</code></pre>\n");
assert!(has(&to_html("\x60\x60\x60\na\n\x60\x60\x60\nb"), "<p>b</p>"));
Ok(())
});
}

#[test]
fn an_unclosed_fence_runs_to_the_end_of_the_document() {
rt::testing::check(|| {
assert_eq!(&*to_html("\x60\x60\x60\na\nb"), "<pre><code>a\nb</code></pre>\n");
Ok(())
});
}

#[test]
fn a_blockquote_nests_paragraphs_and_quotes() {
rt::testing::check(|| {
assert_eq!(&*to_html("> a\n> b"), "<blockquote>\n<p>a\nb</p>\n</blockquote>\n");
assert_eq!(&*to_html("> > x"), "<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n</blockquote>\n");
Ok(())
});
}

#[test]
fn lists_keep_their_markers_order_and_checkboxes() {
rt::testing::check(|| {
assert_eq!(&*to_html("- a\n- b"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n");
assert!(has(&to_html("3. a\n4. b"), "<ol start=\"3\">"));
assert!(has(&to_html("1) a"), "<li>a</li>"));
assert!(has(&to_html("- [x] done"), "<input type=\"checkbox\" disabled checked> done"));
assert!(has(&to_html("- [ ] todo"), "<input type=\"checkbox\" disabled> todo"));
Ok(())
});
}

#[test]
fn a_nested_list_stays_inside_its_item() {
rt::testing::check(|| {
assert_eq!(&*to_html("- a\n  - b\n- c"), "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n<li>c</li>\n</ul>\n");
Ok(())
});
}

#[test]
fn a_blank_line_between_items_makes_a_loose_list() {
rt::testing::check(|| {
let h: Str = to_html("- a\n\n- b");
assert!(has(&h, "<li><p>a</p>"));
assert!(has(&h, "<li><p>b</p>"));
Ok(())
});
}

#[test]
fn a_pipe_table_aligns_its_columns() {
rt::testing::check(|| {
let h: Str = to_html("| a | b |\n|:--|--:|\n| 1 | 2 |");
assert!(has(&h, "<table>"));
assert!(has(&h, "<th style=\"text-align: left\">a</th>"));
assert!(has(&h, "<th style=\"text-align: right\">b</th>"));
assert!(has(&h, "<td style=\"text-align: right\">2</td>"));
assert!(has(&to_html("|a|b|\n|:-:|:-:|\n|x|y|"), "text-align: center"));
Ok(())
});
}

#[test]
fn a_table_keeps_an_escaped_pipe_inside_a_cell() {
rt::testing::check(|| {
assert!(has(&to_html("| a |\n|---|\n| x \\| y |"), "<td>x | y</td>"));
Ok(())
});
}

#[test]
fn inline_emphasis_code_and_strikethrough() {
rt::testing::check(|| {
assert_eq!(&*to_html("*a* _b_ **c** __d__"), "<p><em>a</em> <em>b</em> <strong>c</strong> <strong>d</strong></p>\n");
assert_eq!(&*to_html("***a***"), "<p><em><strong>a</strong></em></p>\n");
assert_eq!(&*to_html("~~c~~ and ~one~"), "<p><del>c</del> and ~one~</p>\n");
assert_eq!(&*to_html("snake_case_name"), "<p>snake_case_name</p>\n");
Ok(())
});
}

#[test]
fn a_code_span_matches_its_backtick_run_and_strips_one_space() {
rt::testing::check(|| {
assert_eq!(&*to_html("\x60a  b\x60"), "<p><code>a  b</code></p>\n");
assert_eq!(&*to_html("\x60\x60 a \x60 b \x60\x60"), "<p><code>a \x60 b</code></p>\n");
assert_eq!(&*to_html("\x60\x60 a \x60\x60"), "<p><code>a</code></p>\n");
assert_eq!(&*to_html("\x60a\nb\x60"), "<p><code>a b</code></p>\n");
Ok(())
});
}

#[test]
fn links_and_images_keep_a_title_and_escape_it() {
rt::testing::check(|| {
assert_eq!(&*to_html("[x](https://e.test \"t&\")"), "<p><a href=\"https://e.test\" title=\"t&amp;\">x</a></p>\n");
assert_eq!(&*to_html("![a](/i.png)"), "<p><img src=\"/i.png\" alt=\"a\"></p>\n");
assert_eq!(&*to_html("[x](<a b>)"), "<p><a href=\"a b\">x</a></p>\n");
assert_eq!(&*to_html("[x](/a(b)c)"), "<p><a href=\"/a(b)c\">x</a></p>\n");
Ok(())
});
}

#[test]
fn an_autolink_becomes_an_anchor_and_a_tag_is_escaped() {
rt::testing::check(|| {
assert_eq!(&*to_html("<https://e.test>"), "<p><a href=\"https://e.test\">https://e.test</a></p>\n");
assert_eq!(&*to_html("<mailto:a@b.c>"), "<p><a href=\"mailto:a@b.c\">mailto:a@b.c</a></p>\n");
assert_eq!(&*to_html("<script>alert(1)</script>"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n");
Ok(())
});
}

#[test]
fn raw_html_passes_only_when_asked() {
rt::testing::check(|| {
let raw: Options = Options { unsafe_html: true, flavor: Flavor::Document, heading_ids: true };
assert_eq!(&*to_html_with("<b>hi</b>", raw), "<p><b>hi</b></p>\n");
assert_eq!(&*to_html("<b>hi</b>"), "<p>&lt;b&gt;hi&lt;/b&gt;</p>\n");
Ok(())
});
}

#[test]
fn a_dangerous_scheme_renders_its_text_without_a_link() {
rt::testing::check(|| {
assert_eq!(&*to_html("[x](javascript:alert(1))"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](JaVaScRiPt:alert(1))"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](<java\tscript:alert(1)>)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](<\t javascript:alert(1)>)"), "<p>x</p>\n");
assert!(!has(&to_html("[x](<\n javascript:alert(1)>)"), "<a "));
assert_eq!(&*to_html("![x](data:text/html,hi)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](vbscript:msgbox)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](httpx:foo)"), "<p>x</p>\n");
assert!(has(&to_html("[x](https://e.test/?a=1&b=2)"), "a=1&amp;b=2"));
Ok(())
});
}

#[test]
fn a_malformed_target_is_text_not_half_a_link() {
rt::testing::check(|| {
assert_eq!(&*to_html("[x](java\tscript:alert(1))"), "<p>[x](java\tscript:alert(1))</p>\n");
assert_eq!(&*to_html("[x](a b)"), "<p>[x](a b)</p>\n");
Ok(())
});
}

#[test]
fn a_relative_path_fragment_and_query_are_safe_targets() {
rt::testing::check(|| {
assert!(has(&to_html("[x](../a/b.md#c)"), "href=\"../a/b.md#c\""));
assert!(has(&to_html("[x](#top)"), "href=\"#top\""));
assert!(has(&to_html("[x](//e.test/a)"), "href=\"//e.test/a\""));
Ok(())
});
}

#[test]
fn a_hard_break_is_a_br_and_a_soft_one_a_newline() {
rt::testing::check(|| {
assert_eq!(&*to_html("a  \nb"), "<p>a<br>\nb</p>\n");
assert_eq!(&*to_html("a\\\nb"), "<p>a<br>\nb</p>\n");
assert_eq!(&*to_html("a\nb"), "<p>a\nb</p>\n");
Ok(())
});
}

#[test]
fn backslash_escapes_punctuation() {
rt::testing::check(|| {
assert_eq!(&*to_html("\\*a\\* \\_b\\_"), "<p>*a* _b_</p>\n");
Ok(())
});
}

#[test]
fn t_500_deep_quotes_render_their_text_and_do_not_overflow() {
rt::testing::check(|| {
let deep: Str = rt::str_concat(&rt::text::repeat("> ", 500), "x");
let h: Str = to_html(&deep);
assert!(has(&h, "x"));
assert_eq!(count(&h, "<blockquote>"), 500);
Ok(())
});
}

#[test]
fn adversarial_inputs_render_without_overflow() {
rt::testing::check(|| {
let opens: Str = rt::text::repeat("[", 20000);
assert!(has(&to_html(&opens), "[["));
let stars: Str = rt::str_concat("a", &rt::text::repeat("*", 20000));
assert!(has(&to_html(&stars), "***"));
let ticks: Str = rt::str_concat("a", &rt::text::repeat("\x60", 20000));
assert!(to_html(&ticks).len() > 20000);
let closers: Str = rt::text::repeat("a](", 10000);
assert!(to_html(&closers).len() > 30000);
let pipes: Str = rt::text::repeat("|a", 10000);
assert!(to_html(&pipes).len() > 20000);
Ok(())
});
}

#[test]
fn ansi_output_styles_indents_and_strips_control_bytes() {
rt::testing::check(|| {
let a: Str = to_ansi("# T\n\n- *a*\n\n\x60x\x60", 40);
assert!(has(&a, "\x1b[1m"));
assert!(has(&a, "• "));
assert!(has(&a, "\x1b[3m"));
assert!(has(&a, "\x1b[36m"));
let evil: Str = to_ansi("before \x1b[31mred\x1b]0;t\x07 after", 80);
assert!(!has(&evil, "\x1b[31m"));
assert!(!has(&evil, "\x1b]"));
Ok(())
});
}

#[test]
fn ansi_shows_a_quote_a_rule_and_a_fence_dimmed() {
rt::testing::check(|| {
let q: Str = to_ansi("> a", 40);
assert!(has(&q, "│"));
assert!(has(&q, "a"));
assert!(has(&to_ansi("---", 40), "───"));
assert!(has(&to_ansi("\x60\x60\x60\nx\n\x60\x60\x60", 40), "\x1b[2m  x"));
Ok(())
});
}

#[test]
fn ansi_aligns_a_table_and_wraps_long_prose() {
rt::testing::check(|| {
let t: Str = to_ansi("| a | b |\n|:--|--:|\n| xx | 1 |", 40);
assert!(has(&t, "│"));
assert!(has(&t, "xx │ 1"));
let long: Str = rt::text::repeat("word ", 20);
let w: Str = to_ansi(&long, 20);
assert!(count(&w, "\n") > 3);
Ok(())
});
}

#[test]
fn ansi_fits_a_wide_table_cell_without_splitting_a_scalar() {
rt::testing::check(|| {
let t: Str = to_ansi("| 日本語のとても長い見出し | b |\n|---|---|\n| 値 | 1 |", 12);
let lines = rt::text::lines_views(&t);
assert_eq!(lines.len() as u64, 3);
assert!(has(lines[0], "日本語の\x1b[0m") && !has(lines[0], "と") && has(lines[0], " │ ") && has(lines[0], "b"));
assert!(has(lines[1], "─┼─"));
assert!(has(lines[2], "値") && has(lines[2], " │ ") && has(lines[2], "1"));
for &ln in lines.iter() {
assert_eq!(ans_width(ln), 12);
}
Ok(())
});
}

#[test]
fn a_scheme_with_rfc_3986_characters_cannot_slip_past_the_allowlist() {
rt::testing::check(|| {
assert_eq!(&*to_html("[x](ms-msdt:foo)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](view-source:https://e.test)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](web+evil:payload)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](a.b+c-d:foo)"), "<p>x</p>\n");
assert!(has(&to_html("[x](a.b/c)"), "href=\"a.b/c\""));
assert!(has(&to_html("[x](a-b_c?q)"), "href=\"a-b_c?q\""));
Ok(())
});
}

#[test]
fn an_image_inside_a_link_label_keeps_the_outer_link() {
rt::testing::check(|| {
assert_eq!(&*to_html("[![alt](img.png)](https://e.test)"), "<p><a href=\"https://e.test\"><img src=\"img.png\" alt=\"alt\"></a></p>\n");
assert_eq!(&*to_html("[a [b] c](/u)"), "<p><a href=\"/u\">a [b] c</a></p>\n");
assert_eq!(&*to_html("[![a](i)](/u)"), "<p><a href=\"/u\"><img src=\"i\" alt=\"a\"></a></p>\n");
Ok(())
});
}

#[test]
fn ansi_drops_the_c1_controls_and_keeps_a_fenced_block_s_newlines() {
rt::testing::check(|| {
let c1: Str = to_ansi("a \u{9b}31mred \u{9d}0;t\u{7} b", 80);
assert!(!has(&c1, "\u{9b}"));
assert!(!has(&c1, "\u{9d}"));
assert!(has(&c1, "red"));
let fenced: Str = to_ansi("\x60\x60\x60\na\nb\n\x60\x60\x60", 40);
assert!(has(&fenced, "  a\n  b"));
Ok(())
});
}

#[test]
fn a_chain_of_link_destinations_that_never_close_stays_linear() {
rt::testing::check(|| {
let s: Str = rt::str_concat(&rt::text::repeat("[a](", 200000), ")");
let h: Str = to_html(&s);
assert!(h.len() > 700000);
Ok(())
});
}

#[test]
fn emphasis_closers_do_not_rescan_a_stack_of_other_delimiters() {
rt::testing::check(|| {
let s: Str = rt::str_concat(&rt::text::repeat("*b ", 100000), &rt::text::repeat("a_ ", 100000));
let h: Str = to_html(&s);
assert!(h.len() > 500000);
Ok(())
});
}

#[test]
fn many_unmatched_angle_brackets_stay_linear() {
rt::testing::check(|| {
let s: Str = rt::text::repeat("<", 600000);
let h: Str = to_html(&s);
assert!(h.len() > 600000);
Ok(())
});
}

#[test]
fn triple_and_odd_tilde_runs_do_not_underflow() {
rt::testing::check(|| {
assert_eq!(&*to_html("x ~~~a~~~"), "<p>x ~<del>a</del>~</p>\n");
assert_eq!(&*to_html("x ~~~a~~ b ~~"), "<p>x ~<del>a</del> b ~~</p>\n");
assert_eq!(&*to_html("x ~~a~~~b~~"), "<p>x <del>a</del>~b~~</p>\n");
assert_eq!(&*to_html("x ~~y ~~~a~~ b~~"), "<p>x <del>y ~<del>a</del> b</del></p>\n");
assert_eq!(&*to_html("x ~~~~a~~~~"), "<p>x <del><del>a</del></del></p>\n");
assert!(has(&to_html("| ~~~a~~~ |\n|---|\n| ~~~b~~ c ~~ |"), "<th>~<del>a</del>~</th>"));
Ok(())
});
}

#[test]
fn nested_malformed_link_destinations_stay_linear() {
rt::testing::check(|| {
let k: u64 = 2000;
let s1: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("](", k)), &rt::str_concat(" a b", &rt::text::repeat(")", k)));
let s2: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("](<", k)), &rt::str_concat("x", &rt::text::repeat(")", k)));
let s3: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("](<", k)), &rt::str_concat("x> b", &rt::text::repeat(")", k)));
let s4: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("]( ", k)), &rt::str_concat("a b", &rt::text::repeat(")", k)));
// Each malformed-destination input finishes under 8M steps.
assert!(html_within_25m(&s1).len() > s1.len());
assert!(html_within_25m(&s2).len() > s2.len());
assert!(html_within_25m(&s3).len() > s3.len());
assert!(html_within_25m(&s4).len() > s4.len());
// Valid destinations still parse accurately both before and after a rejected candidate.
assert_eq!(&*to_html("[bad](a b) [ok](  https://e.test  \"hi\"  ) [ang](  <a b>  't'  ) [empty]()"), "<p>[bad](a b) <a href=\"https://e.test\" title=\"hi\">ok</a> <a href=\"a b\" title=\"t\">ang</a> <a href=\"\">empty</a></p>\n");
Ok(())
});
}

#[test]
fn ansi_sequence_end_skips_osc_sequences_until_bel_or_st() {
rt::testing::check(|| {
let bel: Str = Str::lit("\x1b]8;;https://example.com\x07link\x1b]8;;\x07");
assert_eq!(heme_ansi::sequence_end(bel.as_bytes(), 0), 25);
assert_eq!(ans_width(&bel), 4);
assert_eq!(&*ans_fit(&bel, 2), "\x1b]8;;https://example.com\x07li\x1b[0m");
let st7: Str = Str::lit("\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\");
assert_eq!(heme_ansi::sequence_end(st7.as_bytes(), 0), 26);
assert_eq!(ans_width(&st7), 4);
let st8: Str = Str::lit("\x1b]0;title\u{009c}ok");
assert_eq!(heme_ansi::sequence_end(st8.as_bytes(), 0), 11);
assert_eq!(ans_width(&st8), 2);
let open: Str = Str::lit("\x1b]0;unterminated");
assert_eq!(heme_ansi::sequence_end(open.as_bytes(), 0), open.len() as u64);
assert_eq!(ans_width(&open), 0);
// CSI sequences still end at their first final byte 0x40..=0x7E.
assert_eq!(heme_ansi::sequence_end(b"\x1b[38;5;196mhi", 0), 11);
assert_eq!(ans_width("\x1b[38;5;196mhi"), 2);
Ok(())
});
}

#[test]
fn wide_ragged_gfm_pipe_tables_stay_bounded_in_steps_and_output_size_no_quadratic_padding_bomb() {
rt::testing::check(|| {
let hdr: Str = rt::str_concat(&rt::text::repeat("|a", 2000), "|\n");
let sep: Str = rt::str_concat(&rt::text::repeat("|-", 2000), "|\n");
let rows: Str = rt::text::repeat("|x|\n", 2000);
let bomb: Str = rt::str_concat(&rt::str_concat(&hdr, &sep), &rows);
// Both HTML and ANSI renders finish under 8M steps each.
let h: Str = html_within_25m(&bomb);
let a: Str = ansi_within_25m(&bomb, 80);
// Output must remain bounded by a small linear multiple of input bytes (previously 40 MB / 24 MB).
assert!((h.len() as u64) < bomb.len() as u64 * 12);
assert!((a.len() as u64) < bomb.len() as u64 * 12);
assert!(has(&h, "<td>x</td>"));
assert!(has(&a, "x"));
// Normal ragged tables still pad every missing cell per GFM.
let small: Str = to_html("| a | b | c |\n|---|---|---|\n| 1 |");
assert_eq!(count(&small, "<td>"), 3);
Ok(())
});
}

#[test]
fn url_allowlist_blocks_del_0x7f_scheme_obfuscation() {
rt::testing::check(|| {
assert!(!safe_url_bytes(b"\x7fjavascript:alert(1)"));
assert!(!safe_url_bytes(b"java\x7fscript:alert(1)"));
assert_eq!(&*to_html("[x](<\x7fjavascript:alert(1)>)"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](<java\x7fscript:alert(1)>)"), "<p>x</p>\n");
assert_eq!(&*to_html("![x](<\x7fdata:text/html,1>)"), "<p>x</p>\n");
Ok(())
});
}

#[test]
fn commonmark_6_3_angle_destinations_and_link_titles_validate_after_malformed_targets() {
rt::testing::check(|| {
// Escaped closing quote and unescaped inner quotes/parens are rejected.
assert!(!has(&to_html("[x](https://e.test \"abc\\\")"), "<a "));
assert!(!has(&to_html("[x](https://e.test \"a\" \"b\")"), "<a "));
assert!(!has(&to_html("[x](https://e.test 'a' 'b')"), "<a "));
assert!(!has(&to_html("[x](https://e.test (a(b)c))"), "<a "));
// Escaped inner delimiters and escaped backslash before closing delimiter remain valid.
assert_eq!(&*to_html("[x](https://e.test (a\\(b\\)c))"), "<p><a href=\"https://e.test\" title=\"a(b)c\">x</a></p>\n");
assert_eq!(&*to_html("[x](https://e.test \"a\\\\\")"), "<p><a href=\"https://e.test\" title=\"a\\\">x</a></p>\n");
// Angle destination supports escaped `\>` and `)` inside `<...>`, rejects `<`, `\n`, and missing space before title.
assert_eq!(&*to_html("[x](<a\\>b>)"), "<p><a href=\"a&gt;b\">x</a></p>\n");
assert_eq!(&*to_html("[x](<a\\<b>)"), "<p><a href=\"a&lt;b\">x</a></p>\n");
assert_eq!(&*to_html("[x](<https://e.test/a)b>)"), "<p><a href=\"https://e.test/a)b\">x</a></p>\n");
assert!(!has(&to_html("[x](<a<b>)"), "<a "));
assert!(!has(&to_html("[x](<a\nb>)"), "<a "));
assert!(!has(&to_html("[x](<https://e.test>\"t\")"), "title="));
// Same rules hold after failed link candidates.
let mixed: Str = Str::lit("[bad](a b) [b2](https://e.test \"a\" \"b\") [b3](https://e.test \"abc\\\") [ok1](<a\\>b>) [ok2](<https://e.test/a)b>) [ok3](https://e.test \"a\\\\\") [b4](<a<b>) [b5](<x>\"t\")");
let mh: Str = to_html(&mixed);
assert!(has(&mh, "<a href=\"a&gt;b\">ok1</a>"));
assert!(has(&mh, "<a href=\"https://e.test/a)b\">ok2</a>"));
assert!(has(&mh, "<a href=\"https://e.test\" title=\"a\\\">ok3</a>"));
assert!(!has(&mh, ">b2</a>") && !has(&mh, ">b3</a>") && !has(&mh, ">b4</a>") && !has(&mh, ">b5</a>"));
// Adversarial nested malformed title and unterminated angle destination stay linear.
let k: u64 = 2000;
let adv_t: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("](", k)), &rt::str_concat("x \"a\" \"b\"", &rt::text::repeat(")", k)));
let adv_e: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", k), &rt::text::repeat("](<", k)), &rt::str_concat("x\\>", &rt::text::repeat(")", k)));
// Malformed title (adv_t, probed 4M < steps <= 8M) and unterminated angle destination
// (adv_e, probed <= 4M) finish under 25M steps each (>= 3x headroom).
assert!(html_within_25m(&adv_t).len() > adv_t.len());
assert!(html_within_25m(&adv_e).len() > adv_e.len());
Ok(())
});
}

/// `doc` rendered through `HtmlStream` in fixed `chunk`-byte slices, `finish` included.
pub(crate) fn stream_html_at(doc: &str, chunk: u64) -> Bytes {
let mut hs: HtmlStream = HtmlStream::new(Options::plain());
let mut out: Bytes = Bytes::with_capacity((doc.len() as u64 * 2 + 64) as usize);
let mut at: u64 = 0;
while at < doc.len() as u64 {
let end: u64 = if doc.len() as u64 - at < chunk {
doc.len() as u64
} else {
at + chunk
};
rt::push_bytes(&mut out, hs.render(&doc[at as usize..end as usize]).as_bytes());
at = end;
}
rt::push_bytes(&mut out, hs.finish().as_bytes());
out
}

#[test]
fn htmlstream_matches_to_html_byte_for_byte_across_every_1_byte_and_random_chunk_split() {
rt::testing::check(|| {
let docs: [Str; 6] = [Str::lit("# Title\n\nParagraph with **bold**, `code`, [a [b](/b)](/a) and AT&amp;T.\n\n> quote\n> more\n\n- a\n- b\n"), Str::lit("\x60\x60\x60rust\n# not a heading\n\nlet x = 1;\n\x60\x60\x60\n\nAfter.\n"), Str::lit("| A | B |\n| --- | ---: |\n| 1 | 2 |\n\nTail paragraph without newline"), Str::lit("Setext\n======\n\n---\n\n<b>raw</b> & caf&eacute; &copy;\n"), Str::lit("# CRLF\r\n\r\nBody one.\r\n\r\n\x60\x60\x60\r\n# fenced\r\n\r\nline\r\n\x60\x60\x60\r\n\r\n# Tail\r\n"), Str::lit("- item\n  \x60\x60\x60\n  indented\n  \x60\x60\x60\n- two\n\n1. first\n2. second")];
for i in 0..docs.len() as u64 {
let doc = &docs[i as usize];
let want: Str = to_html(doc);
// A 1-byte split puts every block boundary, fence body and CRLF pair across calls.
let one: Bytes = stream_html_at(doc, 1);
assert!(&one == want.as_bytes());
// Deterministic pseudo-random chunk sizes 1..=13, so block, inline and CRLF splits combine.
let mut rng: Rng = rt::rand::seeded(0x9e3779b97f4a7c15 + i);
for _round in 0..24u64 {
let mut hs: HtmlStream = HtmlStream::new(Options::plain());
let mut out: Bytes = Bytes::with_capacity((doc.len() as u64 * 2 + 64) as usize);
let mut at: u64 = 0;
while at < doc.len() as u64 {
let take: u64 = 1 + rng.below(13);
let end: u64 = if doc.len() as u64 - at < take {
doc.len() as u64
} else {
at + take
};
rt::push_bytes(&mut out, hs.render(&doc[at as usize..end as usize]).as_bytes());
at = end;
}
rt::push_bytes(&mut out, hs.finish().as_bytes());
assert!(&out == want.as_bytes());
}
}
// Closed fences and headings flush as soon as they arrive; an open tail waits for finish.
let mut hs: HtmlStream = HtmlStream::new(Options::plain());
assert_eq!(&*hs.render("\x60\x60\x60\nx\n\x60\x60\x60\n"), "<pre><code>x</code></pre>\n");
assert_eq!(&*hs.render("hello"), "");
assert_eq!(&*hs.render(" world"), "");
assert_eq!(&*hs.finish(), "<p>hello world</p>\n");
assert_eq!(&*hs.finish(), "");
// Deeply nested links and emphasis split mid-token still render one anchor.
let nested: Str = Str::lit("[a *[b **c**](/b)* d](/a)");
let streamed: Bytes = stream_html_at(&nested, 1);
assert!(&streamed == to_html(&nested).as_bytes());
assert!(has(&to_html(&nested), "[a <em><a href=\"/b\">b <strong>c</strong></a></em> d](/a)"));
Ok(())
});
}

#[test]
fn breaks_code_spans_and_fence_language_use_the_correct_source_boundary() {
rt::testing::check(|| {
assert_eq!(&*common("x &#32;&#32;\ny"), "<p>x   \ny</p>\n");
assert_eq!(&*common("a\t  \nb\t\nc"), "<p>a<br />\nb\nc</p>\n");
assert_eq!(&*common("x ````z \\``code`"), "<p>x ````z `<code>code</code></p>\n");
assert_eq!(&*common("~~~&#32;md&#32;foo\nx\n~~~"), "<pre><code class=\"language-md\">x\n</code></pre>\n");
assert_eq!(&*common("<http://a.b/\x00>"), "<p><a href=\"http://a.b/%EF%BF%BD\">http://a.b/\u{fffd}</a></p>\n");
Ok(())
});
}

#[test]
fn a_bookmark_replays_exactly_once_at_every_byte_even_within_a_scalar_or_crlf() {
rt::testing::check(|| {
let src = "\u{feff}# Test\r\n\r\n[🌿][ref]\r\n\r\n- list\n  - two\n\n| [ref] | c |\r\n| :--- | ---: |\r\n| www.a.b | x |\n\n[ref]: /ok";
let input = src.as_bytes();
let expected = to_html_with(src, Options::gfm());
assert!(has(&expected, "<h1>Test</h1>\n") && count(&expected, "href=\"/ok\"") == 2);
for cut in 0..(input.len() as u64 + 1) {
let mut r = Renderer::html(Options::gfm());
let mut out: Vec<u8> = Vec::with_capacity(512);
r.feed(&input[..cut as usize], &mut out);
let written = (&out).len() as u64;
let point = begin_index(&mut r);
r.feed(&input[cut as usize..input.len()], &mut out);
assert_eq!((&out).len() as u64, written);
rewind(&mut r, point);
r.feed(&input[cut as usize..input.len()], &mut out);
r.finish_into(&mut out);
assert_eq!(&*rt::vec_::into_str_lossy(out), &*expected);
}
Ok(())
});
}

#[test]
fn a_line_may_keep_only_a_prefix_of_a_quote_run_around_a_list() {
rt::testing::check(|| {
let doc = "> > > x\n> >\n> > - a\n> > - b\n>\n> y";
assert_eq!(&*common(doc), "<blockquote>\n<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n</blockquote>\n<p>y</p>\n</blockquote>\n");
Ok(())
});
}

#[test]
fn code_before_and_after_emphasis_preserves_escaping_and_hard_breaks() {
rt::testing::check(|| {
assert_eq!(&*common("word ` <&> `\n*then* `a\nb`  \n**done**"), "<p>word <code>&lt;&amp;&gt;</code>\n<em>then</em> <code>a b</code><br />\n<strong>done</strong></p>\n");
assert_eq!(&*common("`a`_b_ `c` *d* `x\u{0000}y`"), "<p><code>a</code><em>b</em> <code>c</code> <em>d</em> <code>x\u{fffd}y</code></p>\n");
Ok(())
});
}

#[test]
fn emphasis_commits_only_complete_matching_runs_and_rolls_back_a_partial_pair() {
rt::testing::check(|| {
assert_eq!(&*common("*one **two** *three* end*"), "<p><em>one <strong>two</strong> <em>three</em> end</em></p>\n");
assert_eq!(&*common("*one **two** end"), "<p>*one <strong>two</strong> end</p>\n");
assert_eq!(&*common("*x y_ z_"), "<p>*x y_ z_</p>\n");
Ok(())
});
}

#[test]
fn a_reused_output_exposes_exactly_the_new_batch_after_a_large_expansion() {
rt::testing::check(|| {
let mut r = Renderer::html(Options::commonmark());
let mut out: Vec<u8> = Vec::with_capacity(0);
let big = rt::text::repeat("abc", 45000);
r.feed(big.as_bytes(), &mut out);
r.feed(b"\n\n", &mut out);
assert_eq!((&out).len() as u64, 135008);
out.clear();
assert_eq!((&out).len() as u64, 0);
r.feed(b"1234. !\n", &mut out);
r.finish_into(&mut out);
assert_eq!(&*rt::vec_::into_str_lossy(out), "<ol start=\"1234\">\n<li>!</li>\n</ol>\n");
Ok(())
});
}

#[test]
fn renderer_html_leaves_malformed_utf_8_to_into_str_lossy_and_repeats_nested_tags_accurately() {
rt::testing::check(|| {
let mut r = Renderer::html(Options::commonmark());
let mut out: Vec<u8> = Vec::with_capacity(16);
r.feed(b"hi\xff!\n\n", &mut out);
r.finish_into(&mut out);
assert!(&out == b"<p>hi\xff!</p>\n");
assert_eq!(&*rt::vec_::into_str_lossy(out), "<p>hi\u{fffd}!</p>\n");
let q = rt::text::repeat("> ", 40);
let open_q = rt::text::repeat("<blockquote>\n", 40);
let close_q = rt::text::repeat("</blockquote>\n", 40);
let html = common(&rt::text(&[&q, &"deep"]));
assert_eq!(&*html, &*rt::text(&[&open_q, &"<p>deep</p>\n", &close_q]));
Ok(())
});
}

#[test]
fn large_render_text_with_deferred_references_matches_indexed_output_across_chunk_boundaries() {
rt::testing::check(|| {
let pad = rt::text::repeat("plain paragraph line without specials\n\n", 2000);
let pad_no_nl = rt::text::repeat("x", 70000);
let pad_crlf = rt::text::repeat("line with crlf\r\n", 4500);
let pad_open = rt::text::repeat("paragraph continuation line\n", 2400);
let pad_a = rt::text::repeat("a", 65520);
let pad_b = rt::text::repeat("b\n\n", 21800);
let cases: [Str; 8] = [rt::text(&[&"[late]\n\n", &pad, &"[late]: /end \"End\"\n"]), rt::text(&[&"[none]\n\n", &pad, &"no definition marker here\n"]), rt::text(&[&"[late]\n\n", &pad, &"```\n[late]: /fenced\n```\n"]), rt::text(&[&"[late]\n\n", &pad_open, &"[late]: /not-interrupting\n"]), rt::text(&[&"[late]\r\n\r\n", &pad_crlf, &"[late]: /crlf\r\n"]), rt::text(&[&"[late]\n\n", &pad_no_nl, &"\n\n[late]: /after-long-line\n"]), rt::text(&[&"[late]\n\n", &pad_a, &"\n\n[late]: /near-64k ", &pad_no_nl, &"\n"]), rt::text(&[&"[late]\n\n", &pad_b, &"[late]: /open\n", &pad_open, &"\n"])];
for doc in cases.iter() {
let want_cm = render_indexed(doc, Renderer::html(Options::commonmark()));
assert_eq!(&*to_html_with(doc, Options::commonmark()), &*want_cm);
let want_gfm = render_indexed(doc, Renderer::html(Options::gfm()));
assert_eq!(&*to_html_with(doc, Options::gfm()), &*want_gfm);
}
// ANSI strips control sequences before parsing, so `]\x1b[0m:` still forms a definition.
let ansi_doc = rt::text(&[&"[late]\n\n", &pad, &"[late]\u{001b}[0m: /ansi\n"]);
assert_eq!(&*to_ansi(&ansi_doc, 80), &*render_indexed(&ansi_doc, Renderer::ansi(80, Flavor::Document)));
Ok(())
});
}

#[test]
fn staged_html_escape_plain_table_rollback_raw_tagfilter_refs_fence_bulk_and_ansi_fast_paths() {
rt::testing::check(|| {
// Plain table crossing 2048B staging flush, lane-31 lone 'w', then rolling back on inline markup,
// escaped pipe, and GFM autolink (verified against indexed render).
let plain_rows = rt::text::repeat("| alpha_worker_01234567890123w | beta_value_0123456789 | gamma |\n", 36);
let tbl = rt::text(&[&"| A | B | C |\n| :--- | :---: | ---: |\n", &plain_rows, &"| ok | *em* | end |\n| esc \\| pipe | x | y |\n| see | www.example.com | z |\n| short |\n| a | b | c | extra |\n"]);
let tbl_html = to_html_with(&tbl, Options::gfm());
assert!(has(&tbl_html, "<em>em</em>"));
assert!(has(&tbl_html, "esc | pipe"));
assert!(has(&tbl_html, "href=\"http://www.example.com\""));
assert!(has(&tbl_html, "alpha_worker_01234567890123w"));
assert!(!has(&tbl_html, "extra"));
assert_eq!(&*tbl_html, &*render_indexed(&tbl, Renderer::html(Options::gfm())));
// Staged HTML/XHTML escaping across 64B and 2048B thresholds.
let esc_body = rt::text::repeat("a<b&c>d\"e'f0123456789abcdef\n", 120);
let long_esc = rt::text(&[&"```txt\n", &esc_body, &"```\n"]);
let h_gfm = to_html_with(&long_esc, Options::gfm());
let h_doc = to_html_with(&long_esc, Options::plain());
assert!(has(&h_gfm, "a&lt;b&amp;c&gt;d&quot;e'f"));
assert!(has(&h_doc, "a&lt;b&amp;c&gt;d&quot;e&#39;f"));
// GFM tagfilter (all 9 disallowed tags, mixed case) + Type 1 & Type 6 raw blocks.
let unsafe_opts = Options { flavor: Flavor::Gfm, unsafe_html: true, heading_ids: false };
let raw_doc = "<TITLE>t</TITLE><TEXTAREA>a</TEXTAREA><STYLE>s</STYLE><XMP>x</XMP><IFRAME>i</IFRAME><NOEMBED>e</NOEMBED><NOFRAMES>f</NOFRAMES><SCRIPT>j</SCRIPT><PLAINTEXT>p\n\n<DIV>ok</DIV>\n\n<pRe>keep</PrE>\n";
let raw_out = to_html_with(raw_doc, unsafe_opts);
assert!(has(&raw_out, "&lt;TITLE>") && has(&raw_out, "&lt;SCRIPT>") && has(&raw_out, "&lt;PLAINTEXT>"));
assert!(has(&raw_out, "&lt;NOEMBED>") && has(&raw_out, "&lt;NOFRAMES>") && has(&raw_out, "&lt;IFRAME>"));
assert!(has(&raw_out, "&lt;STYLE>") && has(&raw_out, "&lt;XMP>") && has(&raw_out, "&lt;TEXTAREA>"));
assert!(has(&raw_out, "<DIV>ok</DIV>") && has(&raw_out, "<pRe>keep</PrE>"));
// Reference lookup: 128B ASCII fast path, >128B fallback, whitespace folding, non-ASCII, duplicate.
let k128 = rt::text::repeat("a", 128);
let k129 = rt::text::repeat("b", 129);
let rdoc = rt::text(&[&"[", &k128, &"] [", &k129, &"] [Foo  \n Bar] [Caf\u{00e9}]\n\n[", &k128, &"]: /one\n[", &k128, &"]: /dup\n[", &k129, &"]: /two\n[foo bar]: /three\n[caf\u{00e9}]: /four\n"]);
let rout = to_html_with(&rdoc, Options::gfm());
assert!(has(&rout, "href=\"/one\"") && !has(&rout, "/dup"));
assert!(has(&rout, "href=\"/two\"") && has(&rout, "href=\"/three\"") && has(&rout, "href=\"/four\""));
// Fence bulk copy: 0..3 leading spaces, tab indent, CRLF mid-fence, chunk split at 17B.
let fdoc = "```\nplain\n one\n  two\n   three\n\ttab\n  `` not close\n   ```\n\n~~~\r\ncrlf\r\n~~~\r\n";
let fout = to_html_with(fdoc, Options::gfm());
assert_eq!(&*fout, &*render_indexed(fdoc, Renderer::html(Options::gfm())));
let mut fs: Vec<u8> = Vec::with_capacity(256);
let mut fr = Renderer::html(Options::gfm());
let fb = fdoc.as_bytes();
let mut fi: u64 = 0;
while fi < fb.len() as u64 {
let fe: u64 = if fb.len() as u64 - fi > 17 {
fi + 17
} else {
fb.len() as u64
};
fr.feed(&fb[fi as usize..fe as usize], &mut fs);
fi = fe;
}
fr.finish_into(&mut fs);
assert_eq!(&*rt::vec_::into_str_lossy(fs), &*fout);
// ANSI plain-ASCII gate (ww straddling lane 31/32, trailing space before newline) & narrow table truncation.
let a30 = rt::text::repeat("a", 30);
let ww32 = rt::text(&[&a30, &" www.example.com"]);
let mut a_out: Vec<u8> = Vec::with_capacity(128);
let mut ar = Renderer::ansi(80, Flavor::Gfm);
ar.feed(ww32.as_bytes(), &mut a_out);
ar.finish_into(&mut a_out);
assert_eq!(&*rt::vec_::into_str_lossy(a_out), &*render_indexed(&ww32, Renderer::ansi(80, Flavor::Gfm)));
let sp_nl = "hello \nworld";
let mut a2: Vec<u8> = Vec::with_capacity(64);
let mut ar2 = Renderer::ansi(80, Flavor::Gfm);
ar2.feed(sp_nl.as_bytes(), &mut a2);
ar2.finish_into(&mut a2);
assert_eq!(&*rt::vec_::into_str_lossy(a2), &*render_indexed(sp_nl, Renderer::ansi(80, Flavor::Gfm)));
let tw = to_ansi("| HeadOne | HeadTwo |\n| --- | ---: |\n| plain | **bold** |\n", 8);
let tw_lines = rt::text::lines_views(&tw);
assert_eq!(tw_lines.len() as u64, 3);
assert!(has(tw_lines[0], "Hea\x1b[0m") && !has(tw_lines[0], "Head") && has(tw_lines[0], " │ "));
assert!(tw_lines[1] == "────┼────");
assert!(has(tw_lines[2], "pla\x1b[0m") && !has(tw_lines[2], "plain") && has(tw_lines[2], "\x1b[1mbol\x1b[0m") && !has(tw_lines[2], "bold"));
// Two columns clamp to the 3-cell floor plus the 3-cell " │ " separator (width 9).
for &ln in tw_lines.iter() {
assert_eq!(ans_width(ln), 9);
}
Ok(())
});
}

pub(crate) fn check_utf8_span(sp: Span, buf: &[u8]) -> Str {
assert!(sp.start <= sp.end && sp.end <= buf.len() as u64);
assert_eq!(sp.len(), sp.end - sp.start);
assert!(sp.is_empty() == (sp.len() == 0));
let sliced = sp.slice(buf);
assert!(sliced == &buf[sp.start as usize..sp.end as usize]);
match bytes_to_str(sliced) { Ok(v) => v, Err(Malformed { .. }) => {
assert!(false);
Str::new()
}, }
}

pub(crate) fn push_quoted(out: &mut Bytes, bs: &[u8]) {
let s = match bytes_to_str(bs) { Ok(v) => v, Err(Malformed { .. }) => {
assert!(false);
Str::new()
}, };
rt::push_byte(out, b'"');
for i in 0u64..s.len() as u64 {
let b = s.as_bytes()[i as usize];
if b == b'\n' {
rt::push_bytes(out, "\\n".as_bytes());
} else if b == b'\r' {
rt::push_bytes(out, "\\r".as_bytes());
} else if b == b'"' {
rt::push_bytes(out, "\\\"".as_bytes());
} else if b == b'\\' {
rt::push_bytes(out, "\\\\".as_bytes());
} else {
rt::push_byte(out, b);
}
}
rt::push_byte(out, b'"');
}

pub(crate) fn record_inlines(text: &[u8], inlines: &mut Inlines, out: &mut Bytes) {
rt::push_bytes(out, "[".as_bytes());
let mut first: bool = true;
inlines.parse(text, |ev| {
if !first {
rt::push_bytes(out, ",".as_bytes());
}
first = false;
match ev {
Inline::Text(t) => {
rt::push_bytes(out, "T:".as_bytes());
push_quoted(out, t);
},
Inline::Code(t) => {
rt::push_bytes(out, "C:".as_bytes());
push_quoted(out, t);
},
Inline::Html(t) => {
rt::push_bytes(out, "H:".as_bytes());
push_quoted(out, t);
},
Inline::Autolink { kind, text: t, safe } => {
let k = match kind {
AutoKind::Uri => Str::lit("u"),
AutoKind::Email => Str::lit("e"),
AutoKind::Address => Str::lit("a"),
AutoKind::Www => Str::lit("w"),
};
let sf = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"A(", &k, &",", &sf, &"):"]).as_bytes());
push_quoted(out, t);
},
Inline::Open(tag) => {
let k = match tag {
Tag::Em => Str::lit("em"),
Tag::Strong => Str::lit("strong"),
Tag::Del => Str::lit("del"),
};
rt::push_bytes(out, rt::text(&[&"<", &k, &">"]).as_bytes());
},
Inline::Close(tag) => {
let k = match tag {
Tag::Em => Str::lit("em"),
Tag::Strong => Str::lit("strong"),
Tag::Del => Str::lit("del"),
};
rt::push_bytes(out, rt::text(&[&"</", &k, &">"]).as_bytes());
},
Inline::Link { dest, title, safe } => {
let sf = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"L(", &sf, &"):"]).as_bytes());
push_quoted(out, dest);
if let Some(tt) = title {
rt::push_bytes(out, "=".as_bytes());
push_quoted(out, tt);
}
},
Inline::EndLink => rt::push_bytes(out, "/L".as_bytes()),
Inline::Image { dest, title, safe } => {
let sf = if safe {
"1"
} else {
"0"
};
rt::push_bytes(out, rt::text(&[&"I(", &sf, &"):"]).as_bytes());
push_quoted(out, dest);
if let Some(tt) = title {
rt::push_bytes(out, "=".as_bytes());
push_quoted(out, tt);
}
},
Inline::EndImage => rt::push_bytes(out, "/I".as_bytes()),
Inline::Break(kind) => {
rt::push_bytes(out, (if matches!(kind, BreakKind::Hard) {
"BR!"
} else {
"BR"
}).as_bytes());
},
}
});
rt::push_bytes(out, "]".as_bytes());
}

pub(crate) fn record_batch(batch: &Batch<'_>, inlines: &mut Inlines, out: &mut Bytes) {
assert!(!batch.events.is_empty());
rt::push_bytes(out, "BATCH{\n".as_bytes());
for i in 0u64..batch.events.len() as u64 {
match batch.events[i as usize] {
Block::Quote(n) => rt::push_bytes(out, rt::text(&[&"  Q(", &n, &")\n"]).as_bytes()),
Block::EndQuote(n) => rt::push_bytes(out, rt::text(&[&"  /Q(", &n, &")\n"]).as_bytes()),
Block::Item { kind, position, task } => {
let ks = match kind {
ListKind::Bullet => Str::lit("B"),
ListKind::Ordered(start) => rt::text(&[&"O(", &start, &")"]),
};
let ps = match position {
ItemPosition::First(fit) => if matches!(fit, Fit::Tight) {
"first:tight"
} else {
"first:loose"
},
ItemPosition::Next => "next",
};
let ts = match task {
TaskState::None => Str::lit("none"),
TaskState::Unchecked => Str::lit("todo"),
TaskState::Checked => Str::lit("done"),
};
rt::push_bytes(out, rt::text(&[&"  LI(", &ks, &",", &ps, &",", &ts, &")\n"]).as_bytes());
},
Block::EndItem => rt::push_bytes(out, "  /LI\n".as_bytes()),
Block::EndList { kind, count: n } => {
let ks = if matches!(kind, ListKind::Bullet) {
"B"
} else {
"O"
};
rt::push_bytes(out, rt::text(&[&"  /L(", &ks, &",", &n, &")\n"]).as_bytes());
},
Block::Heading { level, text } => {
let s = check_utf8_span(text, batch.text);
rt::push_bytes(out, rt::text(&[&"  H", &level, &"[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_quoted(out, s.as_bytes());
rt::push_bytes(out, " ".as_bytes());
record_inlines(text.slice(batch.text), inlines, out);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Para { text, .. } => {
let s = check_utf8_span(text, batch.text);
let tight = if is_tight_para(batch.events, i) {
"tight"
} else {
"loose"
};
rt::push_bytes(out, rt::text(&[&"  P(", &tight, &")[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_quoted(out, s.as_bytes());
rt::push_bytes(out, " ".as_bytes());
record_inlines(text.slice(batch.text), inlines, out);
rt::push_bytes(out, "\n".as_bytes());
},
Block::Rule => rt::push_bytes(out, "  HR\n".as_bytes()),
Block::Code { info, text } => {
let is_ = check_utf8_span(info, batch.text);
let ts = check_utf8_span(text, batch.text);
rt::push_bytes(out, rt::text(&[&"  CODE[", &info.start, &"..", &info.end, &"|", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_quoted(out, is_.as_bytes());
rt::push_bytes(out, ":".as_bytes());
push_quoted(out, ts.as_bytes());
rt::push_bytes(out, "\n".as_bytes());
},
Block::Raw(text) => {
let ts = check_utf8_span(text, batch.text);
rt::push_bytes(out, rt::text(&[&"  RAW[", &text.start, &"..", &text.end, &"]="]).as_bytes());
push_quoted(out, ts.as_bytes());
rt::push_bytes(out, "\n".as_bytes());
},
Block::Table { text, layout } => {
let _ = check_utf8_span(text, batch.text);
let tbl = text.slice(batch.text);
assert!(layout.start <= layout.end && layout.end <= batch.columns.len() as u64);
assert!(layout.body <= tbl.len() as u64);
rt::push_bytes(out, "  TBL[".as_bytes());
for c in layout.start..layout.end {
if c > layout.start {
rt::push_bytes(out, ",".as_bytes());
}
let col = batch.columns[c as usize];
let cs = check_utf8_span(col.cell, tbl);
let al = match col.align {
Align::None => Str::lit("n"),
Align::Left => Str::lit("l"),
Align::Right => Str::lit("r"),
Align::Center => Str::lit("c"),
};
rt::push_bytes(out, rt::text(&[&al, &":"]).as_bytes());
push_quoted(out, cs.as_bytes());
}
rt::push_bytes(out, "]".as_bytes());
let mut at: u64 = layout.body;
let mut cells: Vec<Span> = Vec::new();
while at < tbl.len() as u64 {
let nl = rt::bytes::find_byte(tbl, at, tbl.len() as u64, 10);
let row = &tbl[at as usize..nl as usize];
split_table_row(row, &mut cells);
rt::push_bytes(out, " ROW(".as_bytes());
for k in 0u64..cells.len() as u64 {
if k > 0 {
rt::push_bytes(out, ",".as_bytes());
}
let cs = check_utf8_span(cells[k as usize], row);
push_quoted(out, cs.as_bytes());
}
rt::push_bytes(out, ")".as_bytes());
at = if nl < tbl.len() as u64 {
nl + 1
} else {
tbl.len() as u64
};
}
rt::push_bytes(out, "\n".as_bytes());
},
}
}
rt::push_bytes(out, "}\n".as_bytes());
}

pub(crate) fn stream_events_trace(src: &str, flavor: Flavor, chunk: u64) -> Str {
let bytes = src.as_bytes();
let mut out = Bytes::with_capacity((src.len() as u64 * 4 + 128) as usize);
let mut stream = EventStream::new(flavor);
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let end: u64 = if bytes.len() as u64 - at < chunk {
bytes.len() as u64
} else {
at + chunk
};
stream.feed(&bytes[at as usize..end as usize], |batch, inlines| record_batch(batch, inlines, &mut out));
at = end;
}
stream.finish(|batch, inlines| record_batch(batch, inlines, &mut out));
// A second finish call after EOF emits nothing.
let mut extra: u64 = 0;
stream.finish(|_, _| {
extra += 1;
});
assert_eq!(extra, 0);
rt::bytes::bytes_::into_str_lossy(out)
}

#[test]
fn eventstream_matches_parse_events_identically_across_1_byte_and_odd_chunk_splits_for_all_block_and_inline_kinds() {
rt::testing::check(|| {
let mut doc_buf = Bytes::new();
rt::push_bytes(&mut doc_buf, "\u{feff}# Title *em* **strong** ~~del~~\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "Subhead 日本語\r\n---\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "Para with ` a\nb `, &amp;, \\*, [ref][r], [bad](javascript:alert(1)), ![alt *🌿*](/i.png \"t\")  \r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "and <https://example.com> <javascript:alert(1)> <user@example.com> mailto:m@b.c www.example.com and <b>tag</b>.\r\n\r\n".as_bytes());
rt::push_bytes(&mut doc_buf, "> > nested quote\n> lazy\n>\n> outer\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "- [x] done\n- [ ] todo\n  - nested\n\n3. three\n4. four\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "- loose a\n\n- loose b\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "---\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "<div>raw block</div>\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "    indented\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "```rust\nlet x = 1\n```\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| Plain | Left | Center | Right |\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| --- | :--- | :---: | ---: |\n".as_bytes());
rt::push_bytes(&mut doc_buf, "| a | `x|y` | p\\|q | 9 |\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "[r]: https://example.com \"Example\"\n\n".as_bytes());
rt::push_bytes(&mut doc_buf, "~~~md\nunclosed fence".as_bytes());
let doc: Str = rt::bytes::bytes_::into_str_lossy(doc_buf);
let mut one_shot = Bytes::with_capacity((doc.len() as u64 * 4 + 128) as usize);
parse_events(&doc, Flavor::Gfm, |batch, inlines| record_batch(batch, inlines, &mut one_shot));
let want: Str = rt::bytes::bytes_::into_str_lossy(one_shot);
// Verify all expected block and inline markers appear in the trace.
let markers: [Str; 32] = [Str::lit("H1["), Str::lit("<em>"), Str::lit("</em>"), Str::lit("<strong>"), Str::lit("<del>"), Str::lit("H2["), Str::lit("Subhead 日本語"), Str::lit("C:\"a b\""), Str::lit("L(1):\"https://example.com\"=\"Example\""), Str::lit("/L"), Str::lit("L(0):\"javascript:alert(1)\""), Str::lit("I(1):\"/i.png\"=\"t\""), Str::lit("/I"), Str::lit("BR!"), Str::lit("A(u,1):\"https://example.com\""), Str::lit("A(e,1):\"user@example.com\""), Str::lit("A(a,1):\"mailto:m@b.c\""), Str::lit("H:\"<b>\""), Str::lit("Q(2)"), Str::lit("/Q(1)"), Str::lit("LI(B,first:tight,done)"), Str::lit("LI(B,next,todo)"), Str::lit("P(tight)["), Str::lit("/L(B,2)"), Str::lit("LI(O(3),first:tight,none)"), Str::lit("LI(O(4),next,none)"), Str::lit("/L(O,1)"), Str::lit("LI(B,first:loose,none)"), Str::lit("P(loose)["), Str::lit("HR\n"), Str::lit("<div>raw block</div>\\n"), Str::lit("\"md\":\"unclosed fence\\n\"")];
for m in markers.iter() {
if !has(&want, m) {
assert!(false, "{}", m);
}
}
let more: [Str; 9] = [Str::lit("A(w,1):\"www.example.com\""), Str::lit("A(u,0):\"javascript:alert(1)\""), Str::lit(",BR,"), Str::lit("RAW["), Str::lit("CODE[0..0|"), Str::lit("\"indented\\n\""), Str::lit("\"rust\":\"let x = 1\\n\""), Str::lit("TBL[n:\"Plain\",l:\"Left\",c:\"Center\",r:\"Right\"]"), Str::lit("ROW(\"a\",\"`x|y`\",\"p\\\\|q\",\"9\")")];
for m in more.iter() {
if !has(&want, m) {
assert!(false, "{}", m);
}
}
// Exact equality across 1-byte (splits CRLF and multi-byte UTF-8), 2, 3, 5, 7, 13, 64, and full-size chunks.
let sizes: [u64; 8] = [1, 2, 3, 5, 7, 13, 64, doc.len() as u64 + 10];
for &sz in sizes.iter() {
assert_eq!(&*stream_events_trace(&doc, Flavor::Gfm, sz), &*want);
}
// Empty and whitespace-only inputs emit zero batches.
assert_eq!(&*stream_events_trace("", Flavor::Gfm, 1), "");
assert_eq!(&*stream_events_trace("   \r\n\t\n\r", Flavor::Gfm, 1), "");
// Span helpers clamp inverted and out-of-bounds spans without trapping.
let sample: &[u8] = b"abcdef";
let oob = Span { start: 4, end: 99 };
let inv = Span { start: 5, end: 2 };
assert_eq!(oob.slice(sample).len() as u64, 0);
assert!(inv.len() == 0 && inv.is_empty() && inv.slice(sample).is_empty());
Ok(())
});
}

#[test]
fn eventstream_preserves_ansi_escapes_handles_long_literal_delimiters_bookmarks_and_empty_chunks() {
rt::testing::check(|| {
// Unlike Renderer.ansi, EventStream does not strip ANSI escape sequences from source bytes.
let raw_ansi = "hi \u{001b}[31mred\u{001b}[0m\n";
let trace = stream_events_trace(raw_ansi, Flavor::Document, 2);
assert!(has(&trace, "\u{001b}[31mred\u{001b}[0m"));
// Flanking delimiter runs longer than 64 bytes enter Tok.Delim (literal == 80) and emit as one Text event.
let stars = rt::text::repeat("*", 80);
let star_left = stream_events_trace(&rt::text(&[&"a ", &stars, &"b"]), Flavor::CommonMark, 7);
assert!(has(&star_left, &rt::text(&[&"[T:\"a \",T:\"", &stars, &"\",T:\"b\"]"])));
let star_right = stream_events_trace(&rt::text(&[&"a", &stars]), Flavor::CommonMark, 7);
assert!(has(&star_right, &rt::text(&[&"[T:\"a\",T:\"", &stars, &"\"]"])));
// Inlines.parse_cell unescapes \| before inline scanning (including inside code spans and with >64B delimiters).
let tbl_doc = rt::text(&[&"| `a \\| b` |\n|---|\n| `x \\| y` and z \\| w |\n| x \\| ", &stars, &"b |\n"]);
let mut cell_out = Bytes::new();
parse_events(&tbl_doc, Flavor::Gfm, |batch, inlines| {
for &ev in batch.events.iter() {
if let Block::Table { text, layout } = ev {
let tbl = text.slice(batch.text);
for c in layout.start..layout.end {
rt::push_bytes(&mut cell_out, "H:".as_bytes());
let hc = batch.columns[c as usize].cell.slice(tbl);
inlines.parse_cell(hc, |iev| match iev {
Inline::Code(t) => {
rt::push_bytes(&mut cell_out, "C:".as_bytes());
push_quoted(&mut cell_out, t);
rt::push_bytes(&mut cell_out, ";".as_bytes());
},
Inline::Text(t) => {
rt::push_bytes(&mut cell_out, "T:".as_bytes());
push_quoted(&mut cell_out, t);
rt::push_bytes(&mut cell_out, ";".as_bytes());
},
_ => {},
});
}
let mut at: u64 = layout.body;
let mut spans: Vec<Span> = Vec::new();
while at < tbl.len() as u64 {
let nl = rt::bytes::find_byte(tbl, at, tbl.len() as u64, 10);
let row = &tbl[at as usize..nl as usize];
split_table_row(row, &mut spans);
for &sp in spans.iter() {
rt::push_bytes(&mut cell_out, "B:".as_bytes());
inlines.parse_cell(sp.slice(row), |iev| match iev {
Inline::Code(t) => {
rt::push_bytes(&mut cell_out, "C:".as_bytes());
push_quoted(&mut cell_out, t);
rt::push_bytes(&mut cell_out, ";".as_bytes());
},
Inline::Text(t) => {
rt::push_bytes(&mut cell_out, "T:".as_bytes());
push_quoted(&mut cell_out, t);
rt::push_bytes(&mut cell_out, ";".as_bytes());
},
_ => {},
});
}
at = if nl < tbl.len() as u64 {
nl + 1
} else {
tbl.len() as u64
};
}
}
}
});
let cell_trace = rt::bytes::bytes_::into_str_lossy(cell_out);
assert!(has(&cell_trace, "H:C:\"a | b\";"));
assert!(has(&cell_trace, "B:C:\"x | y\";T:\" and z | w\";"));
assert!(has(&cell_trace, &rt::text(&[&"B:T:\"x | \";T:\"", &stars, &"\";T:\"b\";"])));
// Block.Code.info stays raw, undecoded, and untrimmed.
let info_trace = stream_events_trace("``` c\\+\\+\nbody\n```\n", Flavor::Gfm, 3);
assert!(has(&info_trace, "\" c\\\\+\\\\+\":\"body\\n\""));
// Deferred forward reference reports deferred_bytes > 0 and replays cleanly via begin_index/rewind.
let src = "# Top\n\n[go][dst]\n\n[dst]: /target\n";
let bytes = src.as_bytes();
let expected = stream_events_trace(src, Flavor::Gfm, bytes.len() as u64);
let mut probe = EventStream::new(Flavor::Gfm);
let mut early_batches: u64 = 0;
probe.feed(b"# Top\n\n", |_, _| {
early_batches += 1;
});
assert!(early_batches == 1 && probe.deferred_bytes() == 0);
probe.feed(b"[go][dst]\n\n", |_, _| {
early_batches += 1;
});
assert!(early_batches == 1 && probe.deferred_bytes() > 0);
for cut in 0u64..(bytes.len() as u64 + 1) {
let mut s = EventStream::new(Flavor::Gfm);
let mut out = Bytes::with_capacity(256);
s.feed(&bytes[..cut as usize], |b, inl| record_batch(b, inl, &mut out));
let before = out.len() as u64;
let point: EventStreamBookmark = s.begin_index();
s.feed(&bytes[cut as usize..bytes.len()], |b, inl| record_batch(b, inl, &mut out));
assert_eq!(out.len() as u64, before);
s.rewind(point);
s.feed(&bytes[cut as usize..bytes.len()], |b, inl| record_batch(b, inl, &mut out));
s.finish(|b, inl| record_batch(b, inl, &mut out));
assert_eq!(&*rt::bytes::bytes_::into_str_lossy(out), &*expected);
}
// Empty chunks are no-ops and do not split a CR/LF pair or trigger premature emission.
let mut es = EventStream::new(Flavor::Gfm);
let mut out_es = Bytes::new();
es.feed(b"", |b, inl| record_batch(b, inl, &mut out_es));
es.feed(b"line1\r", |b, inl| record_batch(b, inl, &mut out_es));
es.feed(b"", |b, inl| record_batch(b, inl, &mut out_es));
es.feed(b"\n\n#\n", |b, inl| record_batch(b, inl, &mut out_es));
es.finish(|b, inl| record_batch(b, inl, &mut out_es));
let es_trace = rt::bytes::bytes_::into_str_lossy(out_es);
assert_eq!(&*es_trace, &*stream_events_trace("line1\r\n\n#\n", Flavor::Gfm, 1));
assert!(has(&es_trace, "H1[0..0]=\"\""));
Ok(())
});
}

#[test]
fn deferred_bytes_counts_partial_lines_and_stored_reference_definitions() {
rt::testing::check(|| {
let mut r = Renderer::html(Options::gfm());
let mut out: Vec<u8> = Vec::with_capacity(64);
let long_url: Str = rt::text::repeat("u", 2000);
let long_key: Str = rt::text::repeat("k", 300);
let def_block: Str = rt::text(&[&"[", &long_key, &"]: /", &long_url, &"\n\n"]);
// While still streaming, deferred_bytes stays 0 even after storing a definition.
r.feed(def_block.as_bytes(), &mut out);
assert_eq!(r.deferred_bytes(), 0);
// Once a forward reference enters deferred mode, stored RefBook bytes are counted.
r.feed(b"[later]\n\n", &mut out);
let after_ref: u64 = r.deferred_bytes();
assert!(after_ref >= 2300);
// An unterminated line buffered in r.partial increases deferred_bytes immediately.
let partial_chunk: Str = rt::text::repeat("x", 1500);
r.feed(partial_chunk.as_bytes(), &mut out);
assert_eq!(r.deferred_bytes(), after_ref + 1500);
// EventStream forwards the same accounting.
let mut es = EventStream::new(Flavor::Gfm);
es.feed(def_block.as_bytes(), |_, _| {});
assert_eq!(es.deferred_bytes(), 0);
es.feed(b"[later]\n\n", |_, _| {});
let es_base: u64 = es.deferred_bytes();
assert!(es_base >= 2300);
es.feed(partial_chunk.as_bytes(), |_, _| {});
assert_eq!(es.deferred_bytes(), es_base + 1500);
Ok(())
});
}

pub(crate) fn assert_src_slice(src: &[u8], sp: Span, want: &str) {
let wb = want.as_bytes();
assert!(sp.start <= sp.end && sp.end <= src.len() as u64);
assert!(sp.slice(src) == wb);
}

pub(crate) fn record_source_batch(batch: &Batch<'_>, raw: &[u8], out: &mut Bytes) {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
rt::push_bytes(out, "B{".as_bytes());
for i in 0u64..batch.events.len() as u64 {
let es: Span = batch.sources[i as usize];
assert!(es.start <= es.end && es.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&i, &"@", &es.start, &"..", &es.end, &":"]).as_bytes());
match batch.events[i as usize] {
Block::Quote(count) => rt::push_bytes(out, rt::text(&[&"Q(", &count, &")"]).as_bytes()),
Block::EndQuote(count) => rt::push_bytes(out, rt::text(&[&"/Q(", &count, &")"]).as_bytes()),
Block::Item { .. } => rt::push_bytes(out, "LI".as_bytes()),
Block::EndItem => rt::push_bytes(out, "/LI".as_bytes()),
Block::EndList { count, .. } => rt::push_bytes(out, rt::text(&[&"/L(", &count, &")"]).as_bytes()),
Block::Rule => rt::push_bytes(out, "HR".as_bytes()),
Block::Heading { level, text } => {
let ts: Span = batch.source_span(text);
assert!(ts.start <= ts.end && ts.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&"H", &level, &"[", &ts.start, &"..", &ts.end, &"]"]).as_bytes());
},
Block::Para { text, .. } => {
let ts: Span = batch.source_span(text);
assert!(ts.start <= ts.end && ts.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&"P[", &ts.start, &"..", &ts.end, &"]"]).as_bytes());
},
Block::Code { info, text } => {
let is_: Span = batch.source_span(info);
let ts: Span = batch.source_span(text);
assert!(is_.start <= is_.end && is_.end <= raw.len() as u64);
assert!(ts.start <= ts.end && ts.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&"C[", &is_.start, &"..", &is_.end, &"|", &ts.start, &"..", &ts.end, &"]"]).as_bytes());
},
Block::Raw(text) => {
let ts: Span = batch.source_span(text);
assert!(ts.start <= ts.end && ts.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&"R[", &ts.start, &"..", &ts.end, &"]"]).as_bytes());
},
Block::Table { text, layout } => {
let ts: Span = batch.source_span(text);
assert!(ts.start <= ts.end && ts.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&"T[", &ts.start, &"..", &ts.end]).as_bytes());
for c in layout.start..layout.end {
let cell = batch.columns[c as usize].cell;
let cs: Span = batch.source_span(Span { start: text.start + cell.start, end: text.start + cell.end });
assert!(cs.start <= cs.end && cs.end <= raw.len() as u64);
rt::push_bytes(out, rt::text(&[&",", &cs.start, &"..", &cs.end]).as_bytes());
}
rt::push_bytes(out, "]".as_bytes());
},
}
rt::push_bytes(out, ";".as_bytes());
}
rt::push_bytes(out, "}".as_bytes());
}

pub(crate) fn source_trace(src: &str, flavor: Flavor, chunk: u64) -> Str {
let raw = src.as_bytes();
let mut out = Bytes::with_capacity((src.len() as u64 * 4 + 128) as usize);
let mut stream = EventStream::new(flavor);
let mut at: u64 = 0;
while at < raw.len() as u64 {
let end: u64 = if raw.len() as u64 - at < chunk {
raw.len() as u64
} else {
at + chunk
};
stream.feed(&raw[at as usize..end as usize], |batch, _| record_source_batch(batch, raw, &mut out));
at = end;
}
stream.finish(|batch, _| record_source_batch(batch, raw, &mut out));
rt::bytes::bytes_::into_str_lossy(out)
}

#[test]
fn batch_source_offsets_match_original_bytes_across_lf_crlf_cr_bom_prefixes_tabs_nul_and_eof() {
rt::testing::check(|| {
// 1. Clean LF-only document: contiguous LF lines coalesce into a single SourceRun per batch.
let lf = "hello\nworld\n\n# Head\n\n---\n\n<div>ok</div>\n\n#\n";
let lf_b = lf.as_bytes();
let mut lf_hits: Vec<Str> = Vec::new();
parse_events(lf, Flavor::Gfm, |batch, _| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0u64..batch.events.len() as u64 {
let es = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Para { text, .. } => {
assert_eq!(batch.runs.len() as u64, 1);
assert!(batch.source_span(text) == text);
assert_src_slice(lf_b, es, "hello\nworld");
assert_src_slice(lf_b, batch.source_span(Span { start: 6, end: 11 }), "world");
lf_hits.push(Str::lit("P"));
},
Block::Heading { text, .. } => {
if text.is_empty() {
assert_eq!(batch.runs.len() as u64, 0);
assert_src_slice(lf_b, es, "#");
assert!(batch.source_span(text) == (Span { start: es.start, end: es.start }));
lf_hits.push(Str::lit("HE"));
} else {
assert_eq!(batch.runs.len() as u64, 1);
assert_src_slice(lf_b, es, "# Head");
assert_src_slice(lf_b, batch.source_span(text), "Head");
lf_hits.push(Str::lit("H"));
}
},
Block::Rule => {
assert_eq!(batch.runs.len() as u64, 0);
assert_src_slice(lf_b, es, "---");
assert_eq!(batch.text.len() as u64, 0);
assert!(batch.source_span(Span { start: 0, end: 0 }) == (Span { start: es.start, end: es.start }));
lf_hits.push(Str::lit("R"));
},
Block::Raw(text) => {
assert_eq!(batch.runs.len() as u64, 1);
assert_src_slice(lf_b, es, "<div>ok</div>");
assert_src_slice(lf_b, batch.source_span(text), "<div>ok</div>\n");
lf_hits.push(Str::lit("X"));
},
_ => { assert!(false); },
}
}
});
assert_eq!(lf_hits.len() as u64, 5);
// 2. BOM + CRLF + setext + nested quotes/lists/tasks + fenced/indented code + table + ref def + NUL + UTF-8 + unterminated EOF.
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "\u{feff}# Title 日本\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "[ref]: /u\r\nSub\r\n---\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "> first\x00a\r\n> second 🌿  \r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "```rust\r\nlet x = 1\r\n```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "  ```rs\r\n\tx\r\n  ```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "    ind1\r\n\r\n    ind2\r\n    \r\n".as_bytes());
rt::push_bytes(&mut buf, "intro\r\n  | A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "- [x] done\r\n\r\n- next\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "~~~md\r\nunclosed".as_bytes());
let doc: Str = rt::bytes::bytes_::into_str_lossy(buf);
let doc_b = doc.as_bytes();
let mut saw: Vec<Str> = Vec::new();
parse_events(&doc, Flavor::Gfm, |batch, _| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0u64..batch.events.len() as u64 {
let es = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Heading { level: 1, text } => {
assert_src_slice(doc_b, es, "# Title 日本");
assert_src_slice(doc_b, batch.source_span(text), "Title 日本");
saw.push(Str::lit("H1"));
},
Block::Heading { level: 2, text } => {
assert_src_slice(doc_b, es, "Sub\r\n---");
assert_src_slice(doc_b, batch.source_span(text), "Sub");
saw.push(Str::lit("H2"));
},
Block::Heading { .. } => { assert!(false); },
Block::Quote(1) => {
assert_src_slice(doc_b, es, "> first\x00a\r\n> second 🌿  ");
saw.push(Str::lit("Q"));
},
Block::EndQuote(1) => {
assert!(es.is_empty());
saw.push(Str::lit("/Q"));
},
Block::Para { text, parent } => {
let s = batch.source_span(text);
if matches!(parent, None) {
if !saw.is_empty() && saw[saw.len() - 1] == "Q" {
assert_src_slice(doc_b, es, "first\x00a\r\n> second 🌿");
assert_src_slice(doc_b, s, "first\x00a\r\n> second 🌿");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start, end: text.start + 7 }), "first\x00a");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + 7, end: text.start + 8 }), "\r\n");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + 8, end: text.end }), "second 🌿");
saw.push(Str::lit("PQ"));
} else {
assert_src_slice(doc_b, es, "intro");
assert_src_slice(doc_b, s, "intro");
saw.push(Str::lit("PI"));
}
} else if saw[saw.len() - 1] == "LI1" {
assert_src_slice(doc_b, es, "done");
assert_src_slice(doc_b, s, "done");
saw.push(Str::lit("PL1"));
} else {
assert_src_slice(doc_b, es, "next");
assert_src_slice(doc_b, s, "next");
saw.push(Str::lit("PL2"));
}
},
Block::Code { info, text } => {
let is_s = batch.source_span(info);
let ts_s = batch.source_span(text);
let ib = info.slice(batch.text);
if ib.len() == 4 {
assert_src_slice(doc_b, es, "```rust\r\nlet x = 1\r\n```");
assert_src_slice(doc_b, is_s, "rust");
assert_src_slice(doc_b, ts_s, "let x = 1\r\n");
saw.push(Str::lit("C1"));
} else if ib.len() == 2 && ib[0] == b'r' {
// Partial tab expansion: 2 spare spaces both map back to the single '\\t' byte.
assert_src_slice(doc_b, es, "```rs\r\n\tx\r\n  ```");
assert_src_slice(doc_b, is_s, "rs");
assert_src_slice(doc_b, ts_s, "\tx\r\n");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start, end: text.start + 1 }), "\t");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + 1, end: text.start + 2 }), "\t");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + 2, end: text.start + 3 }), "x");
saw.push(Str::lit("C2"));
} else if info.is_empty() {
assert_src_slice(doc_b, es, "    ind1\r\n\r\n    ind2");
assert_src_slice(doc_b, ts_s, "ind1\r\n\r\n    ind2\r\n");
saw.push(Str::lit("C3"));
} else {
// Unterminated EOF: synthetic '\\n' maps to zero bytes at doc.len (never OOB).
assert_src_slice(doc_b, es, "~~~md\r\nunclosed");
assert_src_slice(doc_b, is_s, "md");
assert_src_slice(doc_b, ts_s, "unclosed");
assert_eq!(ts_s.end, doc_b.len() as u64);
saw.push(Str::lit("C4"));
}
},
Block::Table { text, layout } => {
assert_src_slice(doc_b, es, "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |");
assert_src_slice(doc_b, batch.source_span(text), "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n");
let c0 = batch.columns[layout.start as usize].cell;
let c1 = batch.columns[(layout.start + 1) as usize].cell;
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + c0.start, end: text.start + c0.end }), "A");
assert_src_slice(doc_b, batch.source_span(Span { start: text.start + c1.start, end: text.start + c1.end }), "B");
saw.push(Str::lit("T"));
},
Block::Item { task: TaskState::Checked, .. } => {
assert_src_slice(doc_b, es, "- [x] done");
saw.push(Str::lit("LI1"));
},
Block::Item { .. } => {
assert_src_slice(doc_b, es, "- next");
saw.push(Str::lit("LI2"));
},
Block::EndItem => {
assert!(es.is_empty());
saw.push(Str::lit("/LI"));
},
Block::EndList { count: 1, .. } => {
assert!(es.is_empty());
saw.push(Str::lit("/L"));
},
_ => { assert!(false); },
}
}
});
assert_eq!(saw.len() as u64, 17);
// 3. Bare CR, mixed CRLF/CR/LF, nested quote partial close, and loose list inside quote.
let mixed = "[r]: /u\r\nSub\r===\r\r```a\rhi\r```\r\n> > a\r\n> b\r\n\r\n> - x\r\n>\r\n> - y\r\n";
let mb = mixed.as_bytes();
let mut mcount: u64 = 0;
parse_events(mixed, Flavor::Gfm, |batch, _| {
assert_eq!(batch.sources.len() as u64, batch.events.len() as u64);
for i in 0u64..batch.events.len() as u64 {
let es = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Heading { text, .. } => {
assert_src_slice(mb, es, "Sub\r===");
assert_src_slice(mb, batch.source_span(text), "Sub");
mcount += 1;
},
Block::Code { info, text } => {
assert_src_slice(mb, es, "```a\rhi\r```");
assert_src_slice(mb, batch.source_span(info), "a");
assert_src_slice(mb, batch.source_span(text), "hi\r");
mcount += 1;
},
Block::Quote(2) => {
assert_src_slice(mb, es, "> > a\r\n> b");
mcount += 1;
},
Block::Quote(1) => {
assert_src_slice(mb, es, "> - x\r\n>\r\n> - y");
mcount += 1;
},
Block::Item { position: ItemPosition::First(..), .. } => {
assert_src_slice(mb, es, "- x");
mcount += 1;
},
Block::Item { position: ItemPosition::Next, .. } => {
assert_src_slice(mb, es, "- y");
mcount += 1;
},
_ => {},
}
}
});
assert_eq!(mcount, 6);
// 4. Tab straddling a quote marker for Raw and Indented blocks keeps event start <= text start.
let tab_doc = ">	<!--x-->
>
>	  a
";
let tb = tab_doc.as_bytes();
let mut tcount: u64 = 0;
parse_events(tab_doc, Flavor::Gfm, |batch, _| {
for i in 0u64..batch.events.len() as u64 {
let es = batch.sources[i as usize];
match batch.events[i as usize] {
Block::Raw(text) => {
let ts = batch.source_span(text);
assert!(es.start <= ts.start);
assert_src_slice(tb, es, "	<!--x-->");
assert_src_slice(tb, ts, "	<!--x-->
");
tcount += 1;
},
Block::Code { text, .. } => {
let ts = batch.source_span(text);
assert!(es.start <= ts.start);
assert_src_slice(tb, es, "	  a");
assert_src_slice(tb, ts, "a
");
tcount += 1;
},
_ => {},
}
}
});
assert_eq!(tcount, 2);
// 5. Marker-only quote lines extend matched Quote (and enclosing container) spans, not unmatched blanks or trailing items.
assert_eq!(&*source_trace("> a\n>\n", Flavor::Gfm, 1), "B{0@0..5:Q(1);1@2..3:P[2..3];2@5..5:/Q(1);}");
assert_eq!(&*source_trace("> a\r\n>\r\n", Flavor::Gfm, 1), "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}");
assert_eq!(&*source_trace("> a\n> \n", Flavor::Gfm, 1), "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}");
assert_eq!(&*source_trace("> > a\n>\n", Flavor::Gfm, 1), "B{0@0..7:Q(2);1@4..5:P[4..5];2@5..5:/Q(1);3@7..7:/Q(1);}");
assert_eq!(&*source_trace(">\n", Flavor::Gfm, 1), "B{0@0..1:Q(1);1@1..1:/Q(1);}");
assert_eq!(&*source_trace("> a\n\n", Flavor::Gfm, 1), "B{0@0..3:Q(1);1@2..3:P[2..3];2@3..3:/Q(1);}");
assert_eq!(&*source_trace("> - a\n>\n", Flavor::Gfm, 1), "B{0@0..7:Q(1);1@2..5:LI;2@4..5:P[4..5];3@5..5:/L(1);4@7..7:/Q(1);}");
assert_eq!(&*source_trace("- > a\n  >\n", Flavor::Gfm, 1), "B{0@0..9:LI;1@2..9:Q(1);2@4..5:P[4..5];3@9..9:/Q(1);4@9..9:/L(1);}");
assert_eq!(&*source_trace("> - > a\n>\n", Flavor::Gfm, 1), "B{0@0..9:Q(1);1@2..7:LI;2@4..7:Q(1);3@6..7:P[6..7];4@7..7:/Q(1);5@7..7:/L(1);6@9..9:/Q(1);}");
Ok(())
});
}

#[test]
fn batch_source_offsets_are_chunk_invariant_across_1_byte_crlf_splits_bookmarks_and_oob_clamping() {
rt::testing::check(|| {
let mut buf = Bytes::new();
rt::push_bytes(&mut buf, "\u{feff}# Top\r\n\r\n<!--x-->\r\n\r\n<div>x</div>\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "> > deep\r\n> shallow\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "[go][dst]\r\n\r\n```sh\r\necho 1\r\n```\r\n\r\n".as_bytes());
rt::push_bytes(&mut buf, "a\r\rb\r\n\r\n[dst]: /ok\r\n".as_bytes());
rt::push_bytes(&mut buf, "tail no eol".as_bytes());
let doc: Str = rt::bytes::bytes_::into_str_lossy(buf);
let raw = doc.as_bytes();
let full = source_trace(&doc, Flavor::Gfm, raw.len() as u64 + 1);
let sizes: [u64; 7] = [1, 2, 3, 5, 7, 13, 32];
for &sz in sizes.iter() {
assert_eq!(&*source_trace(&doc, Flavor::Gfm, sz), &*full);
}
// Bookmark + rewind at every single byte boundary (including mid-BOM, mid-CRLF, and mid-line).
let bm_doc = "\u{feff}<!--x-->\r\n\r\n[go][r]\r\n\r\n[r]: /t\r\n";
let bm_b = bm_doc.as_bytes();
let bm_want = source_trace(bm_doc, Flavor::Gfm, bm_b.len() as u64);
for cut in 0u64..(bm_b.len() as u64 + 1) {
let mut s = EventStream::new(Flavor::Gfm);
let mut out = Bytes::new();
s.feed(&bm_b[..cut as usize], |b, _| record_source_batch(b, bm_b, &mut out));
let pt = s.begin_index();
s.feed(&bm_b[cut as usize..bm_b.len()], |_, _| {
assert!(false);
});
s.rewind(pt);
s.feed(&bm_b[cut as usize..bm_b.len()], |b, _| record_source_batch(b, bm_b, &mut out));
s.finish(|b, _| record_source_batch(b, bm_b, &mut out));
assert_eq!(&*rt::bytes::bytes_::into_str_lossy(out), &*bm_want);
}
// Trailing bare CR at EOF vs split CRLF with intervening empty chunk, plus empty/whitespace docs.
assert_eq!(&*source_trace("", Flavor::Gfm, 1), "");
assert_eq!(&*source_trace("   \r\n\r\n", Flavor::Gfm, 1), "");
let mut es = EventStream::new(Flavor::Gfm);
let mut seen_raw: u64 = 0;
// Type 2 HTML comment closes on the same line, so it flushes immediately once \r vs \r\n resolves.
es.feed(b"<!--x-->\r", |_, _| {
seen_raw += 1;
});
assert_eq!(seen_raw, 0);
es.feed(b"", |_, _| {
seen_raw += 1;
});
assert_eq!(seen_raw, 0);
es.feed(b"\n", |batch, _| if let Block::Raw(text) = batch.events[0] {
assert!(batch.source_span(text) == (Span { start: 0, end: 10 }));
assert!(batch.sources[0] == (Span { start: 0, end: 8 }));
seen_raw += 1;
});
assert_eq!(seen_raw, 1);
es.finish(|_, _| {
seen_raw += 1;
});
assert_eq!(seen_raw, 1);
let mut bare = EventStream::new(Flavor::Gfm);
let mut seen_bare: u64 = 0;
bare.feed(b"<!--x-->\r", |_, _| {
seen_bare += 1;
});
assert_eq!(seen_bare, 0);
bare.finish(|batch, _| if let Block::Raw(text) = batch.events[0] {
assert!(batch.source_span(text) == (Span { start: 0, end: 9 }));
assert!(batch.sources[0] == (Span { start: 0, end: 8 }));
seen_bare += 1;
});
assert_eq!(seen_bare, 1);
// Out-of-bounds, inverted, and empty-span clamping never trap and stay monotonic.
parse_events("ab\r\ncd", Flavor::Gfm, |batch, _| {
let len: u64 = batch.text.len() as u64;
assert!(batch.source_span(Span { start: 0, end: 999 }) == (Span { start: 0, end: 6 }));
assert!(batch.source_span(Span { start: 999, end: 1200 }) == (Span { start: 6, end: 6 }));
assert!(batch.source_span(Span { start: 4, end: 1 }) == (Span { start: 5, end: 5 }));
assert!(batch.source_span(Span { start: 99, end: 2 }) == (Span { start: 6, end: 6 }));
let mut prev: u64 = 0;
for k in 0u64..(len + 1) {
let e = batch.source_span(Span { start: k, end: k });
assert!(e.start == e.end && e.start >= prev && e.end <= 6);
prev = e.start;
}
});
Ok(())
});
}

pub(crate) fn trace_reused_stream(s: &mut EventStream, src: &str, chunk: u64) -> Str {
let bytes = src.as_bytes();
let mut out = Bytes::with_capacity((src.len() as u64 * 4 + 128) as usize);
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let end: u64 = if bytes.len() as u64 - at < chunk {
bytes.len() as u64
} else {
at + chunk
};
s.feed(&bytes[at as usize..end as usize], |batch, inlines| record_batch(batch, inlines, &mut out));
at = end;
}
s.finish(|batch, inlines| record_batch(batch, inlines, &mut out));
rt::bytes::bytes_::into_str_lossy(out)
}

#[test]
fn eventstream_reset_and_renderer_reset_match_fresh_instances_across_interleaved_states_and_reuse_capacity() {
rt::testing::check(|| {
let docs: [Str; 8] = [Str::lit("\u{feff}# Intro *em*\r\n\r\nSee [r] and **bold**.\r\n\r\n[r]: https://example.com \"T\"\r\n"), Str::lit("Plain [r] without ref def here.\n"), Str::lit("> > nested\n> ```rust\n> unclosed fence"), Str::lit("```js\r\nconst x = 1\r\n```\r\n| A | B |\r\n| - | - |\r\n| 1 | 2 |\r\n"), Str::lit("bare cr\rline two\r"), Str::new(), Str::lit("\u{feff}BOM again\r\n---\r\n"), Str::lit("***a** ***b* [d][k]\n\n[k]: /ok\n")];
let mut reused = EventStream::new(Flavor::Gfm);
reused.reset();
reused.reset();
let chunks: [u64; 3] = [1, 3, 4096];
for ci in 0u64..3 {
let ch: u64 = chunks[ci as usize];
for di in 0u64..8 {
let src = &docs[di as usize];
let got: Str = trace_reused_stream(&mut reused, src, ch);
let want: Str = stream_events_trace(src, Flavor::Gfm, ch);
assert_eq!(&*got, &*want);
reused.reset();
assert_eq!(reused.deferred_bytes(), 0);
}
}
// Abort mid-stream (unclosed fence + pending CR), mid-Deferred, and mid-begin_index without rewind.
reused.feed(b"```rust\nlet unfinished = 1\r", |_, _| {});
reused.reset();
assert_eq!(&*trace_reused_stream(&mut reused, "\n# AfterCR\n", 1), &*stream_events_trace("\n# AfterCR\n", Flavor::Gfm, 1));
reused.reset();
reused.feed(b"[pending][later]\n\nparagraph", |_, _| {});
assert!(reused.deferred_bytes() > 0);
reused.reset();
assert_eq!(reused.deferred_bytes(), 0);
let mut immediate: u64 = 0;
reused.feed(b"Hello\n\n", |_, _| {
immediate += 1;
});
assert_eq!(immediate, 1);
reused.reset();
let _abandoned = reused.begin_index();
reused.feed(b"[secret]: https://leak.test\n", |_, _| {});
reused.reset();
assert_eq!(&*trace_reused_stream(&mut reused, "[secret]\n", 64), &*stream_events_trace("[secret]\n", Flavor::Gfm, 64));
// Warmed EventStream parses a second identical document with zero heap allocations.
let sample: Str = Str::lit("# Heading\n\n- one *a* **b**\n- two `code`\n\n```rust\nlet x = 1\n```\n");
reused.reset();
reused.feed(sample.as_bytes(), |batch, inl| {
for &ev in batch.events.iter() {
match ev {
Block::Para { text, .. } | Block::Heading { text, .. } => inl.parse(text.slice(batch.text), |_| {}),
_ => {},
}
}
});
reused.finish(|_, _| {});
reused.reset();
let a0: u64 = heap_allocs();
let mut cnt: u64 = 0;
reused.feed(sample.as_bytes(), |batch, inl| {
for &ev in batch.events.iter() {
cnt += 1;
match ev {
Block::Para { text, .. } | Block::Heading { text, .. } => inl.parse(text.slice(batch.text), |_| {
cnt += 1;
}),
_ => {},
}
}
});
reused.finish(|batch, _| {
cnt += batch.events.len() as u64;
});
let a1: u64 = heap_allocs();
assert!(cnt > 0 && a1 == a0);
// Renderer.reset isolates heading slugs in HTML mode and pending ANSI escapes in ANSI mode.
let mut hr = Renderer::html(Options::plain());
let mut o1: Vec<u8> = Vec::with_capacity(64);
hr.feed(b"# Same\n\n# Same\n", &mut o1);
hr.finish_into(&mut o1);
let h1: Str = rt::vec_::into_str_lossy(o1);
hr.reset();
let mut o2: Vec<u8> = Vec::with_capacity(64);
hr.feed(b"# Same\n\n# Same\n", &mut o2);
hr.finish_into(&mut o2);
assert_eq!(&*rt::vec_::into_str_lossy(o2), &*h1);
let mut ar = Renderer::ansi(40, Flavor::Gfm);
let mut ao1: Vec<u8> = Vec::with_capacity(64);
ar.feed(b"\x1b[31", &mut ao1);
ar.reset();
let mut ao2: Vec<u8> = Vec::with_capacity(64);
ar.feed(b"clean **text**\n", &mut ao2);
ar.finish_into(&mut ao2);
assert_eq!(&*rt::vec_::into_str_lossy(ao2), &*to_ansi("clean **text**\n", 40));
Ok(())
});
}

#[test]
fn is_angle_autolink_matches_commonmark_6_5_uri_and_email_bodies() {
rt::testing::check(|| {
assert!(is_angle_autolink(b"https://example.com/a$b$"));
assert!(is_angle_autolink(b"HTTP://EXAMPLE.COM"));
assert!(is_angle_autolink(b"mailto:a@b.c"));
assert!(is_angle_autolink(b"user@example.com"));
assert!(is_angle_autolink(b"user$x$@localhost"));
assert!(is_angle_autolink(b"a$x$@b"));
assert!(is_angle_autolink(b"first.last+tag$1@sub-1.example.org"));
assert!(!is_angle_autolink(b""));
assert!(!is_angle_autolink(b"a:b"));
assert!(!is_angle_autolink(b"http://a b"));
assert!(!is_angle_autolink(b"https://a>b"));
assert!(!is_angle_autolink(b"https://a<b"));
assert!(!is_angle_autolink(b"a>b@c.d"));
assert!(!is_angle_autolink(b"a@b>c.d"));
assert!(!is_angle_autolink(b"x@y.z](dest)"));
assert!(!is_angle_autolink(b"a b@c.d"));
assert!(!is_angle_autolink(b"a@b..c"));
assert!(!is_angle_autolink(b"a@-b.c"));
assert!(!is_angle_autolink(b"a@b-.c"));
assert!(!is_angle_autolink(b"@localhost"));
assert!(!is_angle_autolink(b"user@"));
assert!(!is_angle_autolink(b"a@b@c"));
assert!(!is_angle_autolink(b"\"quoted\"@example.com"));
let mut long_lbl = Bytes::with_capacity(70);
rt::push_bytes(&mut long_lbl, "a@".as_bytes());
for _k in 0u64..64 {
rt::push_byte(&mut long_lbl, b'b');
}
assert!(!is_angle_autolink(&long_lbl));
Ok(())
});
}

#[test]
fn renderer_reset_restores_flavor_after_cross_flavor_rewind_and_drops_oversized_reference_slug_maps() {
rt::testing::check(|| {
let mut cm: Renderer = Renderer::html(Options { flavor: Flavor::CommonMark, unsafe_html: false, heading_ids: true });
let cm_bm: Bookmark = begin_index(&mut cm);
let mut gfm: Renderer = Renderer::html(Options { flavor: Flavor::Gfm, unsafe_html: false, heading_ids: true });
rewind(&mut gfm, cm_bm);
gfm.reset();
let mut out: Vec<u8> = Vec::with_capacity(64);
gfm.feed(b"| A | B |\n| - | - |\n| 1 | 2 |\n", &mut out);
gfm.finish_into(&mut out);
assert!(rt::vec_::into_str_lossy(out).contains("<table>"));
let mut big: Bytes = Bytes::with_capacity(8192);
for i in 0u64..400 {
rt::push_bytes(&mut big, rt::text(&[&"# Heading ", &i, &"\n[r", &i, &"]: https://e.test/", &i, &"\n"]).as_bytes());
}
rt::push_bytes(&mut big, "\n[r0] [r399]\n".as_bytes());
let mut out2: Vec<u8> = Vec::with_capacity(256);
gfm.reset();
gfm.feed(&big, &mut out2);
gfm.finish_into(&mut out2);
assert!(gfm.doc.scratch.blk.inl.refs.map.len() > 256);
assert!(gfm.doc.scratch.slugs.len() > 256);
gfm.reset();
assert!(gfm.doc.scratch.blk.inl.refs.map.is_empty());
assert!(gfm.doc.scratch.slugs.is_empty());
let mut out3: Vec<u8> = Vec::with_capacity(64);
gfm.feed(b"[r0] [r399]\n", &mut out3);
gfm.finish_into(&mut out3);
let html3: Str = rt::vec_::into_str_lossy(out3);
assert!(!html3.contains("https://e.test/") && html3.contains("[r0]"));
Ok(())
});
}

#[test]
fn empty_list_item_followed_by_multiple_blank_lines_keeps_one_list_and_controls() {
rt::testing::check(|| {
let cm: Options = Options::commonmark();
let ul_loose: Str = Str::lit("<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n");
// 1 (control), 2, 3 blank lines, trailing marker spaces, whitespace-only blanks and CRLF.
assert_eq!(&*to_html_with("-\n\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n\n\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n\n\n\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-   \n\n\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n   \n\t\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n     \n     \n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\r\n\r\n\r\n- a\r\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\r\r\r- a\r", cm), &*ul_loose);
// Middle and consecutive empty items, plus 2/3-space indented and leading-indented siblings.
assert_eq!(&*to_html_with("- a\n-\n\n\n- b\n", cm), "<ul>\n<li>\n<p>a</p>\n</li>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("-\n\n\n-\n\n\n- a\n", cm), "<ul>\n<li></li>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("-\n\n\n  - a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n\n\n   - a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("  -\n\n\n  - a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("  -\n\n\n- a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("-\n\n\n", cm), "<ul>\n<li></li>\n</ul>\n");
// Default and GFM flavors share the same block scanner.
assert_eq!(&*to_html("-\n\n\n- a\n"), "<ul>\n<li></li>\n<li><p>a</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("-\n\n\n- a\n", Options::gfm()), &*ul_loose);
// Streaming split across the blank lines and source spans (empty item span stays 0..1).
let mut hs: HtmlStream = HtmlStream::new(cm);
let mut streamed: Bytes = Bytes::new();
rt::push_bytes(&mut streamed, hs.render("-\n\n").as_bytes());
rt::push_bytes(&mut streamed, hs.render("\n").as_bytes());
rt::push_bytes(&mut streamed, hs.render("- a\n").as_bytes());
rt::push_bytes(&mut streamed, hs.finish().as_bytes());
assert_eq!(&*bytes_to_str(&streamed)?, &*ul_loose);
assert_eq!(&*source_trace("-\n\n\n- a\n", Flavor::CommonMark, 1), "B{0@0..1:LI;1@1..1:/LI;2@4..7:LI;3@6..7:P[6..7];4@7..7:/L(1);}");
// Inside a blockquote: quote-blank lines (including spaces/tabs) keep the list; bare blank splits.
assert_eq!(&*to_html_with("> -\n>\n>\n> - a\n", cm), "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n");
assert_eq!(&*to_html_with("> -\n>   \n> \t\n> - a\n", cm), "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n");
assert_eq!(&*to_html_with("> -\n>\n\n> - a\n", cm), "<blockquote>\n<ul>\n<li></li>\n</ul>\n</blockquote>\n<blockquote>\n<ul>\n<li>a</li>\n</ul>\n</blockquote>\n");
// Separator types: matching unordered/ordered join; mismatched markers split and stay tight.
assert_eq!(&*to_html_with("*\n\n\n* a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("+\n\n\n+ a\n", cm), &*ul_loose);
assert_eq!(&*to_html_with("1.\n\n\n2. a\n", cm), "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("1)\n\n\n2) a\n", cm), "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("3.\n\n\n9. a\n", cm), "<ol start=\"3\">\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("-\n\n\n* a\n", cm), "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n");
assert_eq!(&*to_html_with("+\n\n\n- a\n", cm), "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n");
assert_eq!(&*to_html_with("1.\n\n\n2) a\n", cm), "<ol>\n<li></li>\n</ol>\n<ol start=\"2\">\n<li>a</li>\n</ol>\n");
assert_eq!(&*to_html_with("-\n\n\n1. a\n", cm), "<ul>\n<li></li>\n</ul>\n<ol>\n<li>a</li>\n</ol>\n");
assert_eq!(&*to_html_with("1.\n\n\n- a\n", cm), "<ol>\n<li></li>\n</ol>\n<ul>\n<li>a</li>\n</ul>\n");
// Loose vs tight controls.
assert_eq!(&*to_html_with("-\n- a\n", cm), "<ul>\n<li></li>\n<li>a</li>\n</ul>\n");
assert_eq!(&*to_html_with("-\n  foo\n", cm), "<ul>\n<li>foo</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n\n\n- b\n", cm), "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n");
// Nested lists: inner sibling, whitespace blank past combined pad, outer sibling, mismatch and multi-level.
let nested_inner_loose: Str = Str::lit("<ul>\n<li>a\n<ul>\n<li>\n<p>b</p>\n</li>\n<li></li>\n<li>\n<p>c</p>\n</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n  + c\n", cm), &*nested_inner_loose);
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n     \n  + c\n", cm), &*nested_inner_loose);
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n    + c\n", cm), &*nested_inner_loose);
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n  * c\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n- d\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n<li>\n<p>d</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n\n  +\n\n\n  + b\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("1.\n   -\n\n\n   - a\n", cm), "<ol>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("1.\n   -\n\n\n2. a\n", cm), "<ol>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("+ * -\n\n\n    - a\n", cm), "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("+ * -\n\n\n  * a\n", cm), "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("+ * -\n\n\n+ a\n", cm), "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n");
// Non-list content after an empty item and blank lines closes the empty item's list (CommonMark §5.2 ex. 280).
assert_eq!(&*to_html_with("-\n\n  foo\n", cm), "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n");
assert_eq!(&*to_html_with("-\n\n\nfoo\n", cm), "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n");
assert_eq!(&*to_html_with("-\n\n\n  foo\n", cm), "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n");
assert_eq!(&*to_html_with("-\n\n\n   foo\n", cm), "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n");
assert_eq!(&*to_html_with("-\n  \n  \n  foo\n", cm), "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n");
assert_eq!(&*to_html_with("-\n\n\n    code\n", cm), "<ul>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n");
assert_eq!(&*to_html_with("-\n\n\n    - a\n", cm), "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n");
assert_eq!(&*to_html_with("  -\n\n\n    - a\n", cm), "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n");
assert_eq!(&*to_html_with("-\n\n\n# hi\n", cm), "<ul>\n<li></li>\n</ul>\n<h1>hi</h1>\n");
assert_eq!(&*to_html_with("-\n\n\n  > q\n", cm), "<ul>\n<li></li>\n</ul>\n<blockquote>\n<p>q</p>\n</blockquote>\n");
assert_eq!(&*to_html_with("-\n\n\n  ```\n  x\n  ```\n", cm), "<ul>\n<li></li>\n</ul>\n<pre><code>x\n</code></pre>\n");
assert_eq!(&*to_html_with("-\n\n\n- - -\n", cm), "<ul>\n<li></li>\n</ul>\n<hr />\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n  para\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n    para\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\n      code\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  + b\n  +\n\n\npara\n", cm), "<ul>\n<li>a\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n</ul>\n<p>para</p>\n");
assert_eq!(&*to_html_with("-\n  +\n\n\n\tfoo\n", cm), "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<p>foo</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("-\n  +\n\n\n\t  foo\n", cm), "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<pre><code>foo\n</code></pre>\n</li>\n</ul>\n");
Ok(())
});
}

#[test]
fn eventstream_bookmark_cross_flavor_rewind_keeps_source_offsets_and_reset_restores_flavor() {
rt::testing::check(|| {
let doc = "[go][r]\n\n| A | B |\n| - | - |\n| 1 | 2 |\n";
let raw = doc.as_bytes();
let mut cm = EventStream::new(Flavor::CommonMark);
let mut early: u64 = 0;
cm.feed(&raw[..9], |_, _| {
early += 1;
});
assert_eq!(early, 0);
let cm_bm: EventStreamBookmark = cm.begin_index();
let mut gfm = EventStream::new(Flavor::Gfm);
gfm.rewind(cm_bm);
let mut out = Bytes::new();
gfm.feed(&raw[9..raw.len()], |batch, _| record_source_batch(batch, raw, &mut out));
gfm.finish(|batch, _| record_source_batch(batch, raw, &mut out));
assert_eq!(&*rt::bytes::bytes_::into_str_lossy(out), "B{0@0..7:P[0..7];}B{0@9..38:P[9..38];}");
let tbl = "| A | B |\n| - | - |\n| 1 | 2 |\n";
let tbl_raw = tbl.as_bytes();
gfm.reset();
let mut after = Bytes::new();
gfm.feed(tbl_raw, |batch, _| record_source_batch(batch, tbl_raw, &mut after));
gfm.finish(|batch, _| record_source_batch(batch, tbl_raw, &mut after));
let restored = rt::bytes::bytes_::into_str_lossy(after);
assert_eq!(&*restored, &*source_trace(tbl, Flavor::Gfm, tbl_raw.len() as u64));
assert!(has(&restored, ":T["));
Ok(())
});
}
