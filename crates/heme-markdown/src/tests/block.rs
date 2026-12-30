//! `pkg/md/block_tests.blood`.
use crate::*;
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
#[allow(unused_imports)]
use crate::tests_render_ansi::*;

#[test]
fn empty_and_whitespace_only_documents_render_empty() {
rt::testing::check(|| {
assert_eq!(&*to_html(""), "");
assert_eq!(&*to_html("   "), "");
assert_eq!(&*to_html("\t  \n\n  \t\n"), "");
assert_eq!(&*to_html("\r\n\r\n  \r"), "");
assert_eq!(&*to_ansi("", 80), "");
assert_eq!(&*to_ansi("  \n\t\n\r\n", 80), "");
Ok(())
});
}

#[test]
fn atx_headings_cover_levels_1_6_indents_tabs_and_closing_hash_rules() {
rt::testing::check(|| {
assert_eq!(&*to_html("# one"), "<h1 id=\"one\">one</h1>\n");
assert_eq!(&*to_html("## two"), "<h2 id=\"two\">two</h2>\n");
assert_eq!(&*to_html("### three"), "<h3 id=\"three\">three</h3>\n");
assert_eq!(&*to_html("#### four"), "<h4 id=\"four\">four</h4>\n");
assert_eq!(&*to_html("##### five"), "<h5 id=\"five\">five</h5>\n");
assert_eq!(&*to_html("###### six"), "<h6 id=\"six\">six</h6>\n");
assert_eq!(&*to_html("####### seven"), "<p>####### seven</p>\n");
assert_eq!(&*to_html("#nospace"), "<p>#nospace</p>\n");
assert_eq!(&*to_html("   # indented"), "<h1 id=\"indented\">indented</h1>\n");
assert_eq!(&*to_html("    # four"), "<pre><code># four</code></pre>\n");
assert_eq!(&*to_html("#\ttabbed"), "<h1 id=\"tabbed\">tabbed</h1>\n");
assert_eq!(&*to_html("# "), "<h1></h1>\n");
assert_eq!(&*to_html("# ###"), "<h1></h1>\n");
assert_eq!(&*to_html("# foo#"), "<h1 id=\"foo\">foo#</h1>\n");
assert_eq!(&*to_html("# foo ###   "), "<h1 id=\"foo\">foo</h1>\n");
assert_eq!(&*to_html("# foo \\###"), "<h1 id=\"foo\">foo ###</h1>\n");
assert_eq!(&*to_html("# foo ### bar"), "<h1 id=\"foo-bar\">foo ### bar</h1>\n");
Ok(())
});
}

pub(crate) fn slug(s: &str) -> Str {
let mut o: Vec<u8> = Vec::with_capacity(s.len() + 6);
write_slug_attr(&mut o, s.as_bytes());
if o.len() > 6 {
rt::text::from_utf8_lossy(&o[5..o.len() - 1])
} else {
Str::new()
}
}

#[test]
fn heading_slugs_keep_underscores_collapse_dashes_and_omit_empty_ids() {
rt::testing::check(|| {
assert_eq!(&*slug("Hello, World!"), "hello-world");
assert_eq!(&*slug("snake_case_id"), "snake_case_id");
assert_eq!(&*slug("a - b --- c"), "a-b-c");
assert_eq!(&*slug("  --trim me--  "), "trim-me");
assert_eq!(&*slug("Line 1\nLine 2"), "line-1-line-2");
assert_eq!(&*slug("日本語"), "");
assert_eq!(&*to_html("# 日本語"), "<h1>日本語</h1>\n");
assert_eq!(&*to_html("# snake_case_fn"), "<h1 id=\"snake_case_fn\">snake_case_fn</h1>\n");
assert_eq!(&*to_html_with("## no id", Options { unsafe_html: false, heading_ids: false, flavor: Flavor::Document }), "<h2>no id</h2>\n");
Ok(())
});
}

#[test]
fn setext_headings_handle_single_markers_indents_multiline_text_and_non_matches() {
rt::testing::check(|| {
assert_eq!(&*to_html("One\n="), "<h1 id=\"one\">One</h1>\n");
assert_eq!(&*to_html("Two\n-"), "<h2 id=\"two\">Two</h2>\n");
assert_eq!(&*to_html("Indented\n   ===   "), "<h1 id=\"indented\">Indented</h1>\n");
assert_eq!(&*to_html("Not setext\n    ==="), "<p>Not setext\n===</p>\n");
assert_eq!(&*to_html("Mixed\n=-="), "<p>Mixed\n=-=</p>\n");
assert_eq!(&*to_html("Line 1\nLine 2\n======"), "<h1 id=\"line-1-line-2\">Line 1\nLine 2</h1>\n");
assert_eq!(&*to_html("foo \\| bar\n---"), "<h2 id=\"foo-bar\">foo | bar</h2>\n");
assert_eq!(&*to_html("Para\n\n---"), "<p>Para</p>\n<hr>\n");
Ok(())
});
}

#[test]
fn thematic_breaks_validate_counts_spacing_indents_and_mixed_markers() {
rt::testing::check(|| {
assert_eq!(&*to_html("***"), "<hr>\n");
assert_eq!(&*to_html("___"), "<hr>\n");
assert_eq!(&*to_html("   -  -  -  "), "<hr>\n");
assert_eq!(&*to_html("----------"), "<hr>\n");
assert_eq!(&*to_html("    ---"), "<pre><code>---</code></pre>\n");
assert_eq!(&*to_html("**"), "<p>**</p>\n");
assert_eq!(&*to_html("*-*"), "<p><em>-</em></p>\n");
assert_eq!(&*to_html("-*-"), "<p>-*-</p>\n");
assert_eq!(&*to_html("---a"), "<p>---a</p>\n");
assert_eq!(&*to_html("para\n***\nafter"), "<p>para</p>\n<hr>\n<p>after</p>\n");
Ok(())
});
}

#[test]
fn fenced_code_blocks_handle_4_runs_info_strings_indents_escapes_and_eof() {
rt::testing::check(|| {
// 4+ fence length and mismatched fence character stay inside content.
assert_eq!(&*to_html("````\n```\n~~~\n````"), "<pre><code>```\n~~~</code></pre>\n");
assert_eq!(&*to_html("~~~~~\n~~~~\n```\n~~~~~"), "<pre><code>~~~~\n```</code></pre>\n");
// Longer closing fence closes a shorter opener.
assert_eq!(&*to_html("```\nhi\n`````"), "<pre><code>hi</code></pre>\n");
// Closing fence with trailing non-space text stays literal.
assert_eq!(&*to_html("```\n``` not close\n```"), "<pre><code>``` not close</code></pre>\n");
// Info string uses only first whitespace-delimited token and unescapes punctuation.
assert_eq!(&*to_html("```rust title=\"main.rs\"\nlet x = 1\n```"), "<pre><code class=\"language-rust\">let x = 1</code></pre>\n");
assert_eq!(&*to_html("```c\\+\\+ extra\nx\n```"), "<pre><code class=\"language-c++\">x</code></pre>\n");
assert_eq!(&*to_html("```a\"b\nx\n```"), "<pre><code class=\"language-a&quot;b\">x</code></pre>\n");
// Backtick inside backtick info string is rejected; allowed inside tilde info string.
assert!(!has(&to_html("```a`b\nx"), "<pre>"));
assert_eq!(&*to_html("~~~a`b\nx\n~~~"), "<pre><code class=\"language-a`b\">x</code></pre>\n");
// Indented opening fence strips up to its own indent from content lines.
assert_eq!(&*to_html("  ```\n  a\n    b\n\n  c\n  ```"), "<pre><code>a\n  b\n\nc</code></pre>\n");
assert_eq!(&*to_html("   ~~~\n x\n   y\n   ~~~"), "<pre><code>x\ny</code></pre>\n");
// Four spaces start indented code, then a nonindented line ends it.
assert_eq!(&*to_html("    ```\nx\n    ```"), "<pre><code>```</code></pre>\n<p>x\n```</p>\n");
// Empty closed and unclosed fences.
assert_eq!(&*to_html("```\n```"), "<pre><code></code></pre>\n");
assert_eq!(&*to_html("```"), "<pre><code></code></pre>\n");
assert_eq!(&*to_html("```\na\n\n```"), "<pre><code>a\n</code></pre>\n");
assert_eq!(&*to_html("~~~py\nprint(1)\nprint(2)"), "<pre><code class=\"language-py\">print(1)\nprint(2)</code></pre>\n");
Ok(())
});
}

#[test]
fn blockquotes_handle_blank_separation_empty_quotes_nested_blocks_and_deep_nesting() {
rt::testing::check(|| {
assert_eq!(&*to_html(">a"), "<blockquote>\n<p>a</p>\n</blockquote>\n");
assert_eq!(&*to_html(">\ta"), "<blockquote>\n<p>a</p>\n</blockquote>\n");
assert_eq!(&*to_html(">"), "<blockquote>\n</blockquote>\n");
// Blank line outside > separates two blockquotes (CommonMark §5.1).
assert_eq!(&*to_html("> first\n\n> second"), "<blockquote>\n<p>first</p>\n</blockquote>\n<blockquote>\n<p>second</p>\n</blockquote>\n");
// Empty > line keeps two paragraphs inside one blockquote.
assert_eq!(&*to_html("> first\n>\n> second"), "<blockquote>\n<p>first</p>\n<p>second</p>\n</blockquote>\n");
// Rich nested blocks inside a quote.
let nested: Str = to_html("> # Head\n>\n> - one\n> - two\n>\n> ~~~\n> code\n> ~~~");
assert!(has(&nested, "<blockquote>"));
assert!(has(&nested, "<h1 id=\"head\">Head</h1>"));
assert!(has(&nested, "<ul>\n<li>one</li>\n<li>two</li>\n</ul>"));
assert!(has(&nested, "<pre><code>code</code></pre>"));
// Deep empty quotes do not emit spurious empty paragraphs.
let empty_deep: Str = rt::text::repeat("> ", 32);
assert_eq!(count(&to_html(&empty_deep), "<blockquote>"), 32);
assert!(!has(&to_html(&empty_deep), "<p>"));
Ok(())
});
}

#[test]
fn lists_separate_distinct_markers_end_at_thematic_breaks_and_support_tabs() {
rt::testing::check(|| {
// Distinct unordered bullets create distinct <ul> elements.
assert_eq!(&*to_html("- a\n* b\n+ c"), "<ul>\n<li>a</li>\n</ul>\n<ul>\n<li>b</li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n");
// Distinct ordered delimiters create distinct <ol> elements.
assert_eq!(&*to_html("1. a\n2) b"), "<ol>\n<li>a</li>\n</ol>\n<ol start=\"2\">\n<li>b</li>\n</ol>\n");
// Thematic breaks terminate a list instead of becoming nested items.
assert_eq!(&*to_html("- a\n- - -"), "<ul>\n<li>a</li>\n</ul>\n<hr>\n");
assert_eq!(&*to_html("* a\n* * *"), "<ul>\n<li>a</li>\n</ul>\n<hr>\n");
// Tabs after marker and after task checkbox.
assert_eq!(&*to_html("-\ta\n-\tb"), "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n");
assert!(has(&to_html("-\t[x] done"), "<input type=\"checkbox\" disabled checked> done"));
assert!(has(&to_html("- [X]\tdone"), "<input type=\"checkbox\" disabled checked> done"));
assert!(!has(&to_html("- [y] nope"), "checkbox"));
// Start at 0, 9-digit limit, 10-digit rejected as paragraph.
assert!(has(&to_html("0. zero"), "<ol start=\"0\">"));
assert!(has(&to_html("999999999. max"), "<ol start=\"999999999\">"));
assert_eq!(&*to_html("1234567890. too long"), "<p>1234567890. too long</p>\n");
// Trailing blank line before a paragraph keeps list tight.
let tight: Str = to_html("- a\n- b\n\nafter");
assert!(has(&tight, "<li>a</li>"));
assert!(has(&tight, "<li>b</li>"));
assert!(has(&tight, "<p>after</p>"));
// Multi-paragraph list item makes list loose.
let multi: Str = to_html("- p1\n\n  p2\n- p3");
assert!(has(&multi, "<li><p>p1</p>\n<p>p2</p>\n</li>"));
// Empty list items stay valid.
assert_eq!(&*to_html("-\n- b"), "<ul>\n<li></li>\n<li>b</li>\n</ul>\n");
Ok(())
});
}

#[test]
fn deeply_nested_lists_and_alternating_quote_lists_use_the_full_nesting_depth() {
rt::testing::check(|| {
let deep_list: Str = rt::str_concat(&rt::text::repeat("- ", 200), "leaf");
let hl: Str = to_html(&deep_list);
assert!(has(&hl, "leaf"));
assert_eq!(count(&hl, "<ul>"), 200);
let alt: Str = rt::str_concat(&rt::text::repeat("> - ", 120), "end");
let ha: Str = to_html(&alt);
assert!(has(&ha, "end"));
assert_eq!(count(&ha, "<blockquote>") + count(&ha, "<ul>"), 240);
Ok(())
});
}

#[test]
fn gfm_pipe_tables_handle_ragged_rows_escapes_alignments_and_block_interrupts() {
rt::testing::check(|| {
// Without outer pipes and single-dash alignment markers.
let bare: Str = to_html("a | b | c | d\n- | :- | -: | :-:\n1 | 2 | 3 | 4");
assert!(has(&bare, "<th>a</th>"));
assert!(has(&bare, "<th style=\"text-align: left\">b</th>"));
assert!(has(&bare, "<th style=\"text-align: right\">c</th>"));
assert!(has(&bare, "<th style=\"text-align: center\">d</th>"));
// Header-only table omits <tbody>.
let head_only: Str = to_html("| only |\n|---|");
assert!(has(&head_only, "<thead>"));
assert!(!has(&head_only, "<tbody>"));
// Ragged short rows padded; ragged long rows truncated.
let ragged: Str = to_html("| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 | 5 |");
assert_eq!(count(&ragged, "<td>"), 6);
assert!(has(&ragged, "<td>1</td>\n<td></td>\n<td></td>"));
assert!(!has(&ragged, "<td>4</td>"));
// Column count mismatch falls back to paragraph.
assert!(!has(&to_html("| a | b |\n|---|\n| 1 | 2 |"), "<table>"));
// Invalid delimiter cell `:` rejected.
assert!(!has(&to_html("| a |\n|:|\n| 1 |"), "<table>"));
// Escaped pipe inside inline code span, double and triple backslash escapes.
assert!(has(&to_html("| h |\n|---|\n| `x \\| y` |"), "<td><code>x | y</code></td>"));
let bs: Str = to_html("| a | b |\n|---|---|\n| x \\\\| y |");
assert!(has(&bs, "<td>x \\</td>"));
assert!(has(&bs, "<td>y</td>"));
assert!(has(&to_html("| h |\n|---|\n| x \\\\\\| y |"), "<td>x \\| y</td>"));
assert!(has(&to_html("\\| a | b \\|\n|---|---|\n\\| 1 | 2 \\|"), "<th>| a</th>"));
// Header with only escaped pipe is not a table.
assert!(!has(&to_html("x \\| y\n|---|"), "<table>"));
// 4-space indented lines are not a table.
assert!(!has(&to_html("    | a | b |\n    |---|---|"), "<table>"));
// Block starts interrupt a table even when they contain `|`.
let after_h: Str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n# Head | two");
assert!(has(&after_h, "</table>\n<h1 id=\"head-two\">Head | two</h1>"));
let after_q: Str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n> q | r");
assert!(has(&after_q, "</table>\n<blockquote>"));
let after_l: Str = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n- item | x");
assert!(has(&after_l, "</table>\n<ul>"));
// Escaped-pipe-only line after table is not swallowed as a row.
let after_p: Str = to_html("| a |\n|---|\n| 1 |\nx \\| y");
assert!(has(&after_p, "</table>\n<p>x | y</p>"));
// Empty cells preserve column structure.
let empty_cells: Str = to_html("| | |\n|---|---|\n|||");
assert_eq!(count(&empty_cells, "<th></th>"), 2);
assert_eq!(count(&empty_cells, "<td></td>"), 2);
Ok(())
});
}

#[test]
fn crlf_and_lone_cr_line_endings_match_lf_identically_in_html_and_ansi() {
rt::testing::check(|| {
let lf: Str = Str::lit("# Title\n\nline1  \nline2\\\nline3\n\n`code\nspan`\n\n```rs\na\nb\n```\n\nSetext\n======\n\n| k | v |\n|:--|--:|\n| x | 1 |\n\n> q1\n> q2\n\n- i1\n- i2\n");
let crlf: Str = Str::lit("# Title\r\n\r\nline1  \r\nline2\\\r\nline3\r\n\r\n`code\r\nspan`\r\n\r\n```rs\r\na\r\nb\r\n```\r\n\r\nSetext\r\n======\r\n\r\n| k | v |\r\n|:--|--:|\r\n| x | 1 |\r\n\r\n> q1\r\n> q2\r\n\r\n- i1\r\n- i2\r\n");
let cr: Str = Str::lit("# Title\r\rline1  \rline2\\\rline3\r\r`code\rspan`\r\r```rs\ra\rb\r```\r\rSetext\r======\r\r| k | v |\r|:--|--:|\r| x | 1 |\r\r> q1\r> q2\r\r- i1\r- i2\r");
let html_lf: Str = to_html(&lf);
assert_eq!(&*to_html(&crlf), &*html_lf);
assert_eq!(&*to_html(&cr), &*html_lf);
assert!(!has(&html_lf, "\r"));
assert!(has(&html_lf, "line1<br>\nline2<br>\nline3"));
assert!(has(&html_lf, "<code>code span</code>"));
let ansi_lf: Str = to_ansi(&lf, 50);
assert_eq!(&*to_ansi(&crlf, 50), &*ansi_lf);
assert_eq!(&*to_ansi(&cr, 50), &*ansi_lf);
assert!(!has(&ansi_lf, "\r"));
Ok(())
});
}

#[test]
fn gfm_pipe_tables_preserve_pipes_inside_backtick_code_spans_and_stay_linear() {
rt::testing::check(|| {
let basic: Str = to_html("| `a|b` | c |\n|---|---|\n| 1 | 2 |");
assert_eq!(&*basic, "<table>\n<thead>\n<tr>\n<th><code>a|b</code></th>\n<th>c</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n<td>2</td>\n</tr>\n</tbody>\n</table>\n");
let dbl: Str = to_html("| ``a | `b` | c`` | d |\n|---|---|\n| ``x|y`` | z |");
assert!(has(&dbl, "<th><code>a | `b` | c</code></th>") && has(&dbl, "<td><code>x|y</code></td>"));
let one: Str = to_html("| `a|b` |\n|---|\n| `x|y` |");
assert!(has(&one, "<th><code>a|b</code></th>") && has(&one, "<td><code>x|y</code></td>"));
let bare: Str = to_html("`a|b` | c\n---|---\n`x|y` | z");
assert!(has(&bare, "<th><code>a|b</code></th>") && has(&bare, "<td><code>x|y</code></td>"));
// Backslash inside code span does not escape its closing backtick.
let trail_bs: Str = to_html("| `a\\` | b |\n|---|---|\n| 1 | 2 |");
assert!(has(&trail_bs, "<th><code>a\\</code></th>") && has(&trail_bs, "<th>b</th>"));
// Escaped opening backtick does not start a code span, so `|` splits cells.
let esc_tick: Str = to_html("| \\`a|b\\` | c |\n|---|---|---|\n| 1 | 2 | 3 |");
assert_eq!(count(&esc_tick, "<th>"), 3);
// Unmatched backtick stays literal and does not swallow the pipe.
let unclosed: Str = to_html("| `a | b |\n|---|---|\n| 1 | 2 |");
assert!(has(&unclosed, "<th>`a</th>") && has(&unclosed, "<th>b</th>"));
// A bare code span containing `|` is not a table header or continuation row.
assert_eq!(&*to_html("`a|b`\n---"), "<h2 id=\"ab\"><code>a|b</code></h2>\n");
assert!(has(&to_html("| a |\n|---|\n| 1 |\n`x|y`"), "</table>\n<p><code>x|y</code></p>\n"));
// 20k-char row with repeated backticks (2,000 paired spans across pipes) finishes under 4M steps.
let adv: Str = rt::str_concat(&rt::text::repeat("| `a ", 4000), "\n|---|");
assert!(html_within_25m(&adv).len() > 20000);
Ok(())
});
}

#[test]
fn duplicate_heading_ids_disambiguate_with_1_2_and_skip_existing_ids() {
rt::testing::check(|| {
assert_eq!(&*to_html("# Hello\n# Hello"), "<h1 id=\"hello\">Hello</h1>\n<h1 id=\"hello-1\">Hello</h1>\n");
let three: Str = to_html("# Hello\n## Hello\nHello\n===");
assert!(has(&three, "<h1 id=\"hello\">Hello</h1>"));
assert!(has(&three, "<h2 id=\"hello-1\">Hello</h2>"));
assert!(has(&three, "<h1 id=\"hello-2\">Hello</h1>"));
// Existing explicit slug `foo-1` is skipped when disambiguating the second `# Foo`.
let col1: Str = to_html("# Foo\n# Foo 1\n# Foo");
assert!(has(&col1, "<h1 id=\"foo\">Foo</h1>"));
assert!(has(&col1, "<h1 id=\"foo-1\">Foo 1</h1>"));
assert!(has(&col1, "<h1 id=\"foo-2\">Foo</h1>"));
// Reverse order: generated `foo-1` forces later `# Foo 1` to `foo-1-1`.
let col2: Str = to_html("# Foo\n# Foo\n# Foo 1");
assert!(has(&col2, "<h1 id=\"foo\">Foo</h1>"));
assert!(has(&col2, "<h1 id=\"foo-1\">Foo</h1>"));
assert!(has(&col2, "<h1 id=\"foo-1-1\">Foo 1</h1>"));
// Separate calls do not leak state, and heading_ids: false omits all ids.
assert_eq!(&*to_html("# Hello"), "<h1 id=\"hello\">Hello</h1>\n");
assert_eq!(&*to_html_with("# Hello\n# Hello", Options { unsafe_html: false, heading_ids: false, flavor: Flavor::Document }), "<h1>Hello</h1>\n<h1>Hello</h1>\n");
// HtmlStream preserves slug deduplication across chunks.
let mut hs: HtmlStream = HtmlStream::new(Options::plain());
assert_eq!(&*hs.render("# Dup\n"), "<h1 id=\"dup\">Dup</h1>\n");
assert_eq!(&*hs.render("# Dup\n"), "<h1 id=\"dup-1\">Dup</h1>\n");
Ok(())
});
}

#[test]
fn split_row_spans_ex_fallback_honors_may_escape_for_pipes_and_backticks() {
rt::testing::check(|| {
let row_pipe: &[u8] = b"``a`` | b\\|c";
let mut spans: Vec<Span> = Vec::new();
split_row_spans_ex(row_pipe, 0, row_pipe.len() as u64, false, &mut spans);
assert_eq!(spans.len() as u64, 3);
assert!(spans[0].slice(row_pipe) == b"``a``");
assert!(spans[1].slice(row_pipe) == b"b\\");
assert!(spans[2].slice(row_pipe) == b"c");
split_row_spans_ex(row_pipe, 0, row_pipe.len() as u64, true, &mut spans);
assert_eq!(spans.len() as u64, 2);
assert!(spans[1].slice(row_pipe) == b"b\\|c");
let row_tick: &[u8] = b"``a`` | \\`b|c\\`";
split_row_spans_ex(row_tick, 0, row_tick.len() as u64, false, &mut spans);
assert_eq!(spans.len() as u64, 2);
assert!(spans[1].slice(row_tick) == b"\\`b|c\\`");
split_row_spans_ex(row_tick, 0, row_tick.len() as u64, true, &mut spans);
assert_eq!(spans.len() as u64, 3);
Ok(())
});
}

#[test]
fn blank_quote_line_inside_a_list_does_not_loosen_enclosing_lists() {
rt::testing::check(|| {
let cm: Options = Options::commonmark();
let gfm: Options = Options::gfm();
let basic: Str = Str::lit("- > - quoted item\n  >\n- next item\n");
let plain: Str = Str::lit("- > - quoted item\n- next item\n");
let quoted: Str = Str::lit("<blockquote>\n<ul>\n<li>quoted item</li>\n</ul>\n</blockquote>\n");
let tight_ul: Str = rt::text(&[&"<ul>\n<li>\n", &quoted, &"</li>\n<li>next item</li>\n</ul>\n"]);
let loose_ul: Str = rt::text(&[&"<ul>\n<li>\n", &quoted, &"</li>\n<li>\n<p>next item</p>\n</li>\n</ul>\n"]);
// Blank `>` after an inner list closes with the quote (CommonMark §5.3).
assert_eq!(&*to_html_with(&basic, cm), &*tight_ul);
assert_eq!(&*to_html_with(&basic, gfm), &*tight_ul);
let after: Str = Str::lit("- > - quoted item\n  >\n  after quote\n- next item\n");
let after_want: Str = rt::text(&[&"<ul>\n<li>\n", &quoted, &"after quote</li>\n<li>next item</li>\n</ul>\n"]);
assert_eq!(&*to_html_with(&after, cm), &*after_want);
// Inner blank `>` still loosens the inner list while keeping the outer list tight.
let ql_a: Str = Str::lit("<li>\n<p>quoted item</p>\n</li>\n");
let ql_b: Str = Str::lit("<li>\n<p>second quoted</p>\n</li>\n");
let ql_box: Str = rt::text(&[&"<blockquote>\n<ul>\n", &ql_a, &ql_b, &"</ul>\n</blockquote>\n"]);
let inner_loose: Str = rt::text(&[&"<ul>\n<li>\n", &ql_box, &"</li>\n<li>next item</li>\n</ul>\n"]);
let two_q: Str = Str::lit("- > - quoted item\n  >\n  > - second quoted\n- next item\n");
let two_qb: Str = Str::lit("- > - quoted item\n  >\n  > \n  > - second quoted\n- next item\n");
assert_eq!(&*to_html_with(&two_q, cm), &*inner_loose);
assert_eq!(&*to_html_with(&two_qb, cm), &*inner_loose);
// Real blank lines outside the quote (and nested lists without quotes) still loosen.
assert_eq!(&*to_html_with("- > - quoted item\n\n- next item\n", cm), &*loose_ul);
assert_eq!(&*to_html_with("- > - quoted item\n  >\n\n- next item\n", cm), &*loose_ul);
let gap_after: Str = rt::text(&[&"<ul>\n<li>\n", &quoted, &"<p>after quote</p>\n</li>\n</ul>\n"]);
assert_eq!(&*to_html_with("- > - quoted item\n\n  after quote\n", cm), &*gap_after);
let inner_ul: Str = Str::lit("<ul>\n<li>inner item</li>\n</ul>\n");
let nested_want: Str = rt::text(&[&"<ul>\n<li>\n", &inner_ul, &"</li>\n<li>\n<p>next item</p>\n</li>\n</ul>\n"]);
assert_eq!(&*to_html_with("- - inner item\n\n- next item\n", cm), &*nested_want);
// Deeper alternating nesting, quote-scoped blanks and partial quote closes.
let deep: Str = Str::lit("- > - > - deep\n  >   >\n  > - mid\n- outer\n");
let deep_in: Str = Str::lit("<blockquote>\n<ul>\n<li>deep</li>\n</ul>\n</blockquote>\n");
let deep_ul: Str = rt::text(&[&"<ul>\n<li>\n", &deep_in, &"</li>\n<li>mid</li>\n</ul>\n"]);
let deep_mid: Str = rt::text(&[&"<blockquote>\n", &deep_ul, &"</blockquote>\n"]);
assert_eq!(&*to_html_with(&deep, cm), &*rt::text(&[&"<ul>\n<li>\n", &deep_mid, &"</li>\n<li>outer</li>\n</ul>\n"]));
let mid_gap: Str = Str::lit("- > - > - deep\n  >\n  > - mid\n- outer\n");
let mid_ul: Str = rt::text(&[&"<ul>\n<li>\n", &deep_in, &"</li>\n<li>\n<p>mid</p>\n</li>\n</ul>\n"]);
let mid_box: Str = rt::text(&[&"<blockquote>\n", &mid_ul, &"</blockquote>\n"]);
assert_eq!(&*to_html_with(&mid_gap, cm), &*rt::text(&[&"<ul>\n<li>\n", &mid_box, &"</li>\n<li>outer</li>\n</ul>\n"]));
let partial: Str = Str::lit("- > > - deep\n  > >\n  > - next in outer quote\n- next outer\n");
let part_next: Str = Str::lit("<ul>\n<li>next in outer quote</li>\n</ul>\n");
let part_box: Str = rt::text(&[&"<blockquote>\n", &deep_in, &part_next, &"</blockquote>\n"]);
let part_want: Str = rt::text(&[&"<ul>\n<li>\n", &part_box, &"</li>\n<li>next outer</li>\n</ul>\n"]);
assert_eq!(&*to_html_with(&partial, cm), &*part_want);
// Trailing blank inside quoted indented code cannot leak past the closing quote.
let code_pre: Str = Str::lit("<pre><code>code\n</code></pre>\n");
let code_box: Str = rt::text(&[&"<blockquote>\n", &code_pre, &"</blockquote>\n"]);
let code_li: Str = rt::text(&[&"<blockquote>\n<ul>\n<li>\n", &code_pre, &"</li>\n</ul>\n</blockquote>\n"]);
let code_want: Str = rt::text(&[&"<ul>\n<li>\n", &code_box, &"</li>\n<li>next item</li>\n</ul>\n"]);
let code_li_want: Str = rt::text(&[&"<ul>\n<li>\n", &code_li, &"</li>\n<li>next item</li>\n</ul>\n"]);
assert_eq!(&*to_html_with("- >     code\n  >\n- next item\n", cm), &*code_want);
assert_eq!(&*to_html_with("- > -     code\n  >\n- next item\n", cm), &*code_li_want);
let code_after: Str = rt::text(&[&"<ul>\n<li>\n", &code_box, &"after quote</li>\n</ul>\n"]);
assert_eq!(&*to_html_with("- >     code\n  >\n  after quote\n", cm), &*code_after);
// Top-level quote controls.
let top_loose: Str = Str::lit("<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("> - a\n>\n> - b\n", cm), &*rt::text(&[&"<blockquote>\n", &top_loose, &"</blockquote>\n"]));
let top_split: Str = Str::lit("<blockquote>\n<ul>\n<li>a</li>\n</ul>\n</blockquote>\n");
assert_eq!(&*to_html_with("> - a\n>\n- b\n", cm), &*rt::text(&[&top_split, &"<ul>\n<li>b</li>\n</ul>\n"]));
// ANSI and 1-byte chunked EventStream parity (tightness and source offsets).
let ansi_basic: Str = render_text(&basic, Renderer::ansi(80, Flavor::Gfm));
assert_eq!(&*ansi_basic, &*render_text(&plain, Renderer::ansi(80, Flavor::Gfm)));
let full: u64 = basic.len() as u64;
let trace: Str = stream_events_trace(&basic, Flavor::CommonMark, 1);
assert_eq!(&*trace, &*stream_events_trace(&basic, Flavor::CommonMark, full));
assert_eq!(&*trace, &*stream_events_trace(&plain, Flavor::CommonMark, 1));
assert_eq!(&*source_trace(&basic, Flavor::Gfm, 1), &*source_trace(&basic, Flavor::Gfm, full));
Ok(())
});
}

#[test]
fn blank_line_after_unterminated_raw_html_block_inside_a_list_loosens_it() {
rt::testing::check(|| {
let mut cm = Options::commonmark();
cm.unsafe_html = true;
let mut gfm = Options::gfm();
gfm.unsafe_html = true;
let mut doc_opts = Options::plain();
doc_opts.unsafe_html = true;
let openers: [(Str, Str); 7] = [(Str::lit("<style>"), Str::lit("&lt;style>")), (Str::lit("<pre>"), Str::lit("<pre>")), (Str::lit("<script>"), Str::lit("&lt;script>")), (Str::lit("<?php"), Str::lit("<?php")), (Str::lit("<![CDATA["), Str::lit("<![CDATA[")), (Str::lit("<!DOCTYPE html"), Str::lit("<!DOCTYPE html")), (Str::lit("<style"), Str::lit("&lt;style"))];
for (open, gfm_open) in openers.iter() {
let src = rt::text(&[&"1. ", &open, &"\n\n1. bar\n"]);
let cm_want = rt::text(&[&"<ol>\n<li>\n", &open, &"\n\n</li>\n<li>\n<p>bar</p>\n</li>\n</ol>\n"]);
let gfm_want = rt::text(&[&"<ol>\n<li>\n", &gfm_open, &"\n\n</li>\n<li>\n<p>bar</p>\n</li>\n</ol>\n"]);
assert_eq!(&*to_html_with(&src, cm), &*cm_want);
assert_eq!(&*to_html_with(&src, gfm), &*gfm_want);
}
let bullet_want = "<ul>\n<li>\n<style>\n\n</li>\n<li>\n<p>bar</p>\n</li>\n</ul>\n";
assert_eq!(&*to_html_with("- <style>\n\n- bar\n", cm), AsRef::<str>::as_ref(&bullet_want));
let doc_want = "<ul>\n<li><style>\n\n</li>\n<li><p>bar</p>\n</li>\n</ul>\n";
assert_eq!(&*to_html_with("- <style>\n\n- bar\n", doc_opts), AsRef::<str>::as_ref(&doc_want));
// Earlier item in the same list also becomes loose.
let three = "1. a\n2. <style>\n\n3. bar\n";
let three_want = rt::str_concat("<ol>\n<li>\n<p>a</p>\n</li>\n<li>\n<style>\n\n</li>\n", "<li>\n<p>bar</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with(three, cm), &*three_want);
// Indented blank line and blank line after body inside an unterminated raw block.
assert_eq!(&*to_html_with("1. <style>\n   \n1. bar\n", cm), "<ol>\n<li>\n<style>\n\n</li>\n<li>\n<p>bar</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("1. <style>\n\n   bar\n\n2. baz\n", cm), "<ol>\n<li>\n<style>\n\nbar\n\n</li>\n<li>\n<p>baz</p>\n</li>\n</ol>\n");
// Non-blank lines after a blank line inside a raw block keep the list tight.
let closed_comment = "1. <!-- c\n\n   -->\n1. x\n";
let closed_want = "<ol>\n<li>\n<!-- c\n\n-->\n</li>\n<li>x</li>\n</ol>\n";
assert_eq!(&*to_html_with(closed_comment, cm), AsRef::<str>::as_ref(&closed_want));
let body_after = "1. <style>\n\n   bar\n1. x\n";
let body_want = "<ol>\n<li>\n<style>\n\nbar\n</li>\n<li>x</li>\n</ol>\n";
assert_eq!(&*to_html_with(body_after, cm), AsRef::<str>::as_ref(&body_want));
// Blank line inside a quoted raw block stays scoped to the quote.
let quoted = "- > <style>\n  >\n- next\n";
let quoted_want = rt::str_concat("<ul>\n<li>\n<blockquote>\n<style>\n\n</blockquote>\n</li>\n", "<li>next</li>\n</ul>\n");
assert_eq!(&*to_html_with(quoted, cm), &*quoted_want);
// Escaped raw HTML (unsafe_html = false) and 1-byte chunked EventStream parity.
let escaped_want = "<ol>\n<li>\n<p>&lt;style&gt;\n</p>\n</li>\n<li>\n<p>bar</p>\n</li>\n</ol>\n";
assert_eq!(&*to_html_with("1. <style>\n\n1. bar\n", Options::commonmark()), AsRef::<str>::as_ref(&escaped_want));
let sample = "1. <style>\n\n1. bar\n";
let full = sample.len() as u64;
assert_eq!(&*stream_events_trace(sample, Flavor::CommonMark, 1), &*stream_events_trace(sample, Flavor::CommonMark, full));
assert_eq!(&*source_trace(sample, Flavor::CommonMark, 1), &*source_trace(sample, Flavor::CommonMark, full));
Ok(())
});
}

#[test]
fn list_item_starting_with_a_link_reference_definition_keeps_text_after_blank_line() {
rt::testing::check(|| {
let cm = Options::commonmark();
let gfm = Options::gfm();
let basic = "1. [docs]: /docs\n\n   Install it.\n2. Run it.\n";
let basic_want = "<ol>\n<li>Install it.</li>\n<li>Run it.</li>\n</ol>\n";
assert_eq!(&*to_html_with(basic, cm), AsRef::<str>::as_ref(&basic_want));
assert_eq!(&*to_html_with(basic, gfm), AsRef::<str>::as_ref(&basic_want));
assert_eq!(&*to_html(basic), AsRef::<str>::as_ref(&basic_want));
// The definition resolves both inside the item and as a forward reference.
let linked = "See [docs].\n\n1. [docs]: /docs\n\n   Install [docs].\n2. Run it.\n";
let linked_want = rt::str_concat("<p>See <a href=\"/docs\">docs</a>.</p>\n<ol>\n", "<li>Install <a href=\"/docs\">docs</a>.</li>\n<li>Run it.</li>\n</ol>\n");
assert_eq!(&*to_html_with(linked, cm), &*linked_want);
// Duplicate definition is still consumed and keeps the item non-empty.
let dup = "[docs]: /first\n\n1. [docs]: /second\n\n   Read [docs].\n";
let dup_want = "<ol>\n<li>Read <a href=\"/first\">docs</a>.</li>\n</ol>\n";
assert_eq!(&*to_html_with(dup, cm), AsRef::<str>::as_ref(&dup_want));
// Multiple definitions, single leading blank line, bullet lists, and quotes.
let multi = "1. [a]: /a\n   [b]: /b\n\n   Use [a] and [b].\n";
assert_eq!(&*to_html_with(multi, cm), "<ol>\n<li>Use <a href=\"/a\">a</a> and <a href=\"/b\">b</a>.</li>\n</ol>\n");
assert_eq!(&*to_html_with("1.\n   [docs]: /docs\n\n   Install it.\n", cm), "<ol>\n<li>Install it.</li>\n</ol>\n");
assert_eq!(&*to_html_with("- [docs]: /docs\n\n  Install it.\n- Run it.\n", cm), "<ul>\n<li>Install it.</li>\n<li>Run it.</li>\n</ul>\n");
assert_eq!(&*to_html_with("> 1. [docs]: /docs\n>\n>    Install it.\n> 2. Run it.\n", cm), &*rt::text(&[&"<blockquote>\n", &basic_want, &"</blockquote>\n"]));
// Blank lines between two real blocks or between peer items still loosen the list.
assert_eq!(&*to_html_with("1. [docs]: /docs\n\n   One.\n\n   Two.\n2. Run.\n", cm), "<ol>\n<li>\n<p>One.</p>\n<p>Two.</p>\n</li>\n<li>\n<p>Run.</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("1. [docs]: /docs\n\n2. Run.\n", cm), "<ol>\n<li></li>\n<li>\n<p>Run.</p>\n</li>\n</ol>\n");
assert_eq!(&*to_html_with("1. [docs]: /docs\n\n   Install it.\n\n2. Run.\n", cm), "<ol>\n<li>\n<p>Install it.</p>\n</li>\n<li>\n<p>Run.</p>\n</li>\n</ol>\n");
// Unindented text and truly empty items still close the list.
assert_eq!(&*to_html_with("1. [docs]: /docs\n\nOutside.\n", cm), "<ol>\n<li></li>\n</ol>\n<p>Outside.</p>\n");
assert_eq!(&*to_html_with("1.\n\n   [docs]: /docs\n\n   Outside [docs].\n", cm), "<ol>\n<li></li>\n</ol>\n<p>Outside <a href=\"/docs\">docs</a>.</p>\n");
// 1-byte chunked streaming and EventStream source-span parity.
let full = linked.len() as u64;
assert_eq!(&*stream_events_trace(linked, Flavor::CommonMark, 1), &*stream_events_trace(linked, Flavor::CommonMark, full));
assert_eq!(&*source_trace(basic, Flavor::CommonMark, 1), &*source_trace(basic, Flavor::CommonMark, basic.len() as u64));
Ok(())
});
}

#[test]
fn trailing_link_reference_definition_keeps_final_list_item_tight() {
rt::testing::check(|| {
let cm = Options::commonmark();
let gfm = Options::gfm();
let single = "- foo\n\n  [a]: /url\n";
let single_want = "<ul>\n<li>foo</li>\n</ul>\n";
assert_eq!(&*to_html_with(single, cm), AsRef::<str>::as_ref(&single_want));
assert_eq!(&*to_html_with(single, gfm), AsRef::<str>::as_ref(&single_want));
assert_eq!(&*to_html(single), AsRef::<str>::as_ref(&single_want));
let linked = "- see [a]\n\n  [a]: /url\n";
let linked_want = "<ul>\n<li>see <a href=\"/url\">a</a></li>\n</ul>\n";
assert_eq!(&*to_html_with(linked, cm), AsRef::<str>::as_ref(&linked_want));
// Ordered, final item of a list, multi-line/multiple defs, and following outside blocks.
assert_eq!(&*to_html_with("1. one\n2. two\n\n   [a]:\n   /url\n", cm), "<ol>\n<li>one</li>\n<li>two</li>\n</ol>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /a\n\n  [b]: /b\n", cm), AsRef::<str>::as_ref(&single_want));
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n\noutside\n", cm), "<ul>\n<li>foo</li>\n</ul>\n<p>outside</p>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n# hi\n", cm), "<ul>\n<li>foo</li>\n</ul>\n<h1>hi</h1>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n+ bar\n", cm), "<ul>\n<li>foo</li>\n</ul>\n<ul>\n<li>bar</li>\n</ul>\n");
// Nested list and quote boundaries match cmark 0.31.2.
assert_eq!(&*to_html_with("- a\n  - b\n\n    [ref]: /url\n", cm), "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- a\n  - b\n\n    [ref]: /url\n- d\n", cm), "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n</ul>\n</li>\n<li>\n<p>d</p>\n</li>\n</ul>\n");
let quoted = "- > - b\n  >\n  >   [ref]: /url\n- d\n";
let quoted_want = rt::str_concat("<ul>\n<li>\n<blockquote>\n<ul>\n<li>b</li>\n</ul>\n</blockquote>\n</li>\n", "<li>d</li>\n</ul>\n");
assert_eq!(&*to_html_with(quoted, cm), &*quoted_want);
// CommonMark 0.31.2 example 317 and any following real block still loosen the list.
assert_eq!(&*to_html_with("- a\n- b\n\n  [ref]: /url\n- d\n", cm), "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n<li>\n<p>d</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n  bar\n", cm), "<ul>\n<li>\n<p>foo</p>\n<p>bar</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\nbar\n", cm), "<ul>\n<li>\n<p>foo</p>\n<p>bar</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [not a def]\n", cm), "<ul>\n<li>\n<p>foo</p>\n<p>[not a def]</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n  # hi\n", cm), "<ul>\n<li>\n<p>foo</p>\n<h1>hi</h1>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n  ---\n", cm), "<ul>\n<li>\n<p>foo</p>\n<hr />\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n  ===\n", cm), "<ul>\n<li>\n<p>foo</p>\n<p>===</p>\n</li>\n</ul>\n");
assert_eq!(&*to_html_with("- foo\n\n  [a]: /url\n  bar\n  ===\n", cm), "<ul>\n<li>\n<p>foo</p>\n<h1>bar</h1>\n</li>\n</ul>\n");
assert!(has(&to_html_with("- foo\n\n  [a] | b\n  --- | ---\n", gfm), "<p>foo</p>"));
assert!(has(&to_html_with("- foo\n\n  [a]: /url\n  | x |\n  | - |\n", gfm), "<p>foo</p>"));
// 1-byte chunked streaming and source-span parity.
assert_eq!(&*stream_events_trace(linked, Flavor::CommonMark, 1), &*stream_events_trace(linked, Flavor::CommonMark, linked.len() as u64));
assert_eq!(&*source_trace(single, Flavor::CommonMark, 1), &*source_trace(single, Flavor::CommonMark, single.len() as u64));
Ok(())
});
}
