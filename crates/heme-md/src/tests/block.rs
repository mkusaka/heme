use super::kit::*;

/// empty and whitespace-only documents render empty
#[test]
fn empty_and_whitespace_only_documents_render_empty() {
    assert!(to_html("").is_empty());
    assert!(to_html("   ").is_empty());
    assert!(to_html("\t  \n\n  \t\n").is_empty());
    assert!(to_html("\r\n\r\n  \r").is_empty());
    assert!(to_ansi("", 80).is_empty());
    assert!(to_ansi("  \n\t\n\r\n", 80).is_empty())
}

/// ATX headings cover levels 1..6, indents, tabs and closing hash rules
#[test]
fn atx_headings_cover_levels_1_6_indents_tabs_and_closing_hash_rules() {
    assert!(to_html("# one") == "<h1 id=\"one\">one</h1>\n");
    assert!(to_html("## two") == "<h2 id=\"two\">two</h2>\n");
    assert!(to_html("### three") == "<h3 id=\"three\">three</h3>\n");
    assert!(to_html("#### four") == "<h4 id=\"four\">four</h4>\n");
    assert!(to_html("##### five") == "<h5 id=\"five\">five</h5>\n");
    assert!(to_html("###### six") == "<h6 id=\"six\">six</h6>\n");
    assert!(to_html("####### seven") == "<p>####### seven</p>\n");
    assert!(to_html("#nospace") == "<p>#nospace</p>\n");
    assert!(to_html("   # indented") == "<h1 id=\"indented\">indented</h1>\n");
    assert!(to_html("    # four") == "<pre><code># four</code></pre>\n");
    assert!(to_html("#\ttabbed") == "<h1 id=\"tabbed\">tabbed</h1>\n");
    assert!(to_html("# ") == "<h1></h1>\n");
    assert!(to_html("# ###") == "<h1></h1>\n");
    assert!(to_html("# foo#") == "<h1 id=\"foo\">foo#</h1>\n");
    assert!(to_html("# foo ###   ") == "<h1 id=\"foo\">foo</h1>\n");
    assert!(to_html("# foo \\###") == "<h1 id=\"foo\">foo ###</h1>\n");
    assert!(to_html("# foo ### bar") == "<h1 id=\"foo-bar\">foo ### bar</h1>\n")
}

/// heading slugs keep underscores, collapse dashes and omit empty ids
#[test]
fn heading_slugs_keep_underscores_collapse_dashes_and_omit_empty_ids() {
    assert!(slug("Hello, World!") == "hello-world");
    assert!(slug("snake_case_id") == "snake_case_id");
    assert!(slug("a - b --- c") == "a-b-c");
    assert!(slug("  --trim me--  ") == "trim-me");
    assert!(slug("Line 1\nLine 2") == "line-1-line-2");
    assert!(slug("日本語").is_empty());
    assert!(to_html("# 日本語") == "<h1>日本語</h1>\n");
    assert!(to_html("# snake_case_fn") == "<h1 id=\"snake_case_fn\">snake_case_fn</h1>\n");
    assert!(
        to_html_with(
            "## no id",
            Options {
                unsafe_html: false,
                heading_ids: false,
                ..Options::plain()
            }
        ) == "<h2>no id</h2>\n"
    )
}

/// setext headings handle single markers, indents, multiline text and non-matches
#[test]
fn setext_headings_handle_single_markers_indents_multiline_text_and_non_matches() {
    assert!(to_html("One\n=") == "<h1 id=\"one\">One</h1>\n");
    assert!(to_html("Two\n-") == "<h2 id=\"two\">Two</h2>\n");
    assert!(to_html("Indented\n   ===   ") == "<h1 id=\"indented\">Indented</h1>\n");
    assert!(to_html("Not setext\n    ===") == "<p>Not setext\n===</p>\n");
    assert!(to_html("Mixed\n=-=") == "<p>Mixed\n=-=</p>\n");
    assert!(to_html("Line 1\nLine 2\n======") == "<h1 id=\"line-1-line-2\">Line 1\nLine 2</h1>\n");
    assert!(to_html("foo \\| bar\n---") == "<h2 id=\"foo-bar\">foo | bar</h2>\n");
    assert!(to_html("Para\n\n---") == "<p>Para</p>\n<hr>\n")
}

/// thematic breaks validate counts, spacing, indents and mixed markers
#[test]
fn thematic_breaks_validate_counts_spacing_indents_and_mixed_markers() {
    assert!(to_html("***") == "<hr>\n");
    assert!(to_html("___") == "<hr>\n");
    assert!(to_html("   -  -  -  ") == "<hr>\n");
    assert!(to_html("----------") == "<hr>\n");
    assert!(to_html("    ---") == "<pre><code>---</code></pre>\n");
    assert!(to_html("**") == "<p>**</p>\n");
    assert!(to_html("*-*") == "<p><em>-</em></p>\n");
    assert!(to_html("-*-") == "<p>-*-</p>\n");
    assert!(to_html("---a") == "<p>---a</p>\n");
    assert!(to_html("para\n***\nafter") == "<p>para</p>\n<hr>\n<p>after</p>\n")
}

/// fenced code blocks handle 4+ runs, info strings, indents, escapes and EOF
#[test]
fn fenced_code_blocks_handle_4_runs_info_strings_indents_escapes_and_eof() {
    // 4+ fence length and mismatched fence character stay inside content.
    assert!(to_html("````\n```\n~~~\n````") == "<pre><code>```\n~~~</code></pre>\n");
    assert!(to_html("~~~~~\n~~~~\n```\n~~~~~") == "<pre><code>~~~~\n```</code></pre>\n");
    // Longer closing fence closes a shorter opener.
    assert!(to_html("```\nhi\n`````") == "<pre><code>hi</code></pre>\n");
    // Closing fence with trailing non-space text stays literal.
    assert!(to_html("```\n``` not close\n```") == "<pre><code>``` not close</code></pre>\n");
    // Info string uses only first whitespace-delimited token and unescapes punctuation.
    assert!(
        to_html("```rust title=\"main.rs\"\nlet x = 1\n```")
            == "<pre><code class=\"language-rust\">let x = 1</code></pre>\n"
    );
    assert!(
        to_html("```c\\+\\+ extra\nx\n```") == "<pre><code class=\"language-c++\">x</code></pre>\n"
    );
    assert!(
        to_html("```a\"b\nx\n```") == "<pre><code class=\"language-a&quot;b\">x</code></pre>\n"
    );
    // Backtick inside backtick info string is rejected; allowed inside tilde info string.
    assert!(!has(to_html("```a`b\nx"), "<pre>"));
    assert!(to_html("~~~a`b\nx\n~~~") == "<pre><code class=\"language-a`b\">x</code></pre>\n");
    // Indented opening fence strips up to its own indent from content lines.
    assert!(to_html("  ```\n  a\n    b\n\n  c\n  ```") == "<pre><code>a\n  b\n\nc</code></pre>\n");
    assert!(to_html("   ~~~\n x\n   y\n   ~~~") == "<pre><code>x\ny</code></pre>\n");
    // Four spaces start indented code, then a nonindented line ends it.
    assert!(to_html("    ```\nx\n    ```") == "<pre><code>```</code></pre>\n<p>x\n```</p>\n");
    // Empty closed and unclosed fences.
    assert!(to_html("```\n```") == "<pre><code></code></pre>\n");
    assert!(to_html("```") == "<pre><code></code></pre>\n");
    assert!(to_html("```\na\n\n```") == "<pre><code>a\n</code></pre>\n");
    assert!(
        to_html("~~~py\nprint(1)\nprint(2)")
            == "<pre><code class=\"language-py\">print(1)\nprint(2)</code></pre>\n"
    )
}

/// blockquotes handle blank separation, empty quotes, nested blocks and deep nesting
#[test]
fn blockquotes_handle_blank_separation_empty_quotes_nested_blocks_and_deep_nesting() {
    assert!(to_html(">a") == "<blockquote>\n<p>a</p>\n</blockquote>\n");
    assert!(to_html(">\ta") == "<blockquote>\n<p>a</p>\n</blockquote>\n");
    assert!(to_html(">") == "<blockquote>\n</blockquote>\n");
    // Blank line outside > separates two blockquotes (CommonMark §5.1).
    assert!(
        to_html("> first\n\n> second")
            == "<blockquote>\n<p>first</p>\n</blockquote>\n<blockquote>\n<p>second</p>\n</blockquote>\n"
    );
    // Empty > line keeps two paragraphs inside one blockquote.
    assert!(
        to_html("> first\n>\n> second")
            == "<blockquote>\n<p>first</p>\n<p>second</p>\n</blockquote>\n"
    );
    // Rich nested blocks inside a quote.
    let nested = to_html("> # Head\n>\n> - one\n> - two\n>\n> ~~~\n> code\n> ~~~");
    assert!(has(&nested, "<blockquote>"));
    assert!(has(&nested, "<h1 id=\"head\">Head</h1>"));
    assert!(has(&nested, "<ul>\n<li>one</li>\n<li>two</li>\n</ul>"));
    assert!(has(&nested, "<pre><code>code</code></pre>"));
    // Deep empty quotes do not emit spurious empty paragraphs.
    let empty_deep = repeat("> ", 32);
    assert!(count(to_html(&empty_deep), "<blockquote>") == 32);
    assert!(!has(to_html(&empty_deep), "<p>"))
}

/// lists separate distinct markers, end at thematic breaks and support tabs
#[test]
fn lists_separate_distinct_markers_end_at_thematic_breaks_and_support_tabs() {
    // Distinct unordered bullets create distinct <ul> elements.
    assert!(
        to_html("- a\n* b\n+ c")
            == "<ul>\n<li>a</li>\n</ul>\n<ul>\n<li>b</li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n"
    );
    // Distinct ordered delimiters create distinct <ol> elements.
    assert!(
        to_html("1. a\n2) b") == "<ol>\n<li>a</li>\n</ol>\n<ol start=\"2\">\n<li>b</li>\n</ol>\n"
    );
    // Thematic breaks terminate a list instead of becoming nested items.
    assert!(to_html("- a\n- - -") == "<ul>\n<li>a</li>\n</ul>\n<hr>\n");
    assert!(to_html("* a\n* * *") == "<ul>\n<li>a</li>\n</ul>\n<hr>\n");
    // Tabs after marker and after task checkbox.
    assert!(to_html("-\ta\n-\tb") == "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n");
    assert!(has(
        to_html("-\t[x] done"),
        "<input type=\"checkbox\" disabled checked> done"
    ));
    assert!(has(
        to_html("- [X]\tdone"),
        "<input type=\"checkbox\" disabled checked> done"
    ));
    assert!(!has(to_html("- [y] nope"), "checkbox"));
    // Start at 0, 9-digit limit, 10-digit rejected as paragraph.
    assert!(has(to_html("0. zero"), "<ol start=\"0\">"));
    assert!(has(to_html("999999999. max"), "<ol start=\"999999999\">"));
    assert!(to_html("1234567890. too long") == "<p>1234567890. too long</p>\n");
    // Trailing blank line before a paragraph keeps list tight.
    let tight = to_html("- a\n- b\n\nafter");
    assert!(has(&tight, "<li>a</li>"));
    assert!(has(&tight, "<li>b</li>"));
    assert!(has(&tight, "<p>after</p>"));
    // Multi-paragraph list item makes list loose.
    let multi = to_html("- p1\n\n  p2\n- p3");
    assert!(has(&multi, "<li><p>p1</p>\n<p>p2</p>\n</li>"));
    // Empty list items stay valid.
    assert!(to_html("-\n- b") == "<ul>\n<li></li>\n<li>b</li>\n</ul>\n")
}

/// deeply nested lists and alternating quote-lists use the full nesting depth
#[test]
fn deeply_nested_lists_and_alternating_quote_lists_use_the_full_nesting_depth() {
    let deep_list = concat(repeat("- ", 200), "leaf");
    let hl = to_html(&deep_list);
    assert!(has(&hl, "leaf"));
    assert!(count(&hl, "<ul>") == 200);
    let alt = concat(repeat("> - ", 120), "end");
    let ha = to_html(&alt);
    assert!(has(&ha, "end"));
    assert!(count(&ha, "<blockquote>") + count(&ha, "<ul>") == 240)
}

/// GFM pipe tables handle ragged rows, escapes, alignments and block interrupts
#[test]
fn gfm_pipe_tables_handle_ragged_rows_escapes_alignments_and_block_interrupts() {
    // Without outer pipes and single-dash alignment markers.
    let bare = to_html("a | b | c | d\n- | :- | -: | :-:\n1 | 2 | 3 | 4");
    assert!(has(&bare, "<th>a</th>"));
    assert!(has(&bare, "<th style=\"text-align: left\">b</th>"));
    assert!(has(&bare, "<th style=\"text-align: right\">c</th>"));
    assert!(has(&bare, "<th style=\"text-align: center\">d</th>"));
    // Header-only table omits <tbody>.
    let head_only = to_html("| only |\n|---|");
    assert!(has(&head_only, "<thead>"));
    assert!(!has(&head_only, "<tbody>"));
    // Ragged short rows padded; ragged long rows truncated.
    let ragged = to_html("| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 | 5 |");
    assert!(count(&ragged, "<td>") == 6);
    assert!(has(&ragged, "<td>1</td>\n<td></td>\n<td></td>"));
    assert!(!has(&ragged, "<td>4</td>"));
    // Column count mismatch falls back to paragraph.
    assert!(!has(to_html("| a | b |\n|---|\n| 1 | 2 |"), "<table>"));
    // Invalid delimiter cell `:` rejected.
    assert!(!has(to_html("| a |\n|:|\n| 1 |"), "<table>"));
    // Escaped pipe inside inline code span, double and triple backslash escapes.
    assert!(has(
        to_html("| h |\n|---|\n| `x \\| y` |"),
        "<td><code>x | y</code></td>"
    ));
    let bs = to_html("| a | b |\n|---|---|\n| x \\\\| y |");
    assert!(has(&bs, "<td>x \\</td>"));
    assert!(has(&bs, "<td>y</td>"));
    assert!(has(
        to_html("| h |\n|---|\n| x \\\\\\| y |"),
        "<td>x \\| y</td>"
    ));
    assert!(has(
        to_html("\\| a | b \\|\n|---|---|\n\\| 1 | 2 \\|"),
        "<th>| a</th>"
    ));
    // Header with only escaped pipe is not a table.
    assert!(!has(to_html("x \\| y\n|---|"), "<table>"));
    // 4-space indented lines are not a table.
    assert!(!has(to_html("    | a | b |\n    |---|---|"), "<table>"));
    // Block starts interrupt a table even when they contain `|`.
    let after_h = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n# Head | two");
    assert!(has(
        &after_h,
        "</table>\n<h1 id=\"head-two\">Head | two</h1>"
    ));
    let after_q = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n> q | r");
    assert!(has(&after_q, "</table>\n<blockquote>"));
    let after_l = to_html("| a | b |\n|---|---|\n| 1 | 2 |\n- item | x");
    assert!(has(&after_l, "</table>\n<ul>"));
    // Escaped-pipe-only line after table is not swallowed as a row.
    let after_p = to_html("| a |\n|---|\n| 1 |\nx \\| y");
    assert!(has(&after_p, "</table>\n<p>x | y</p>"));
    // Empty cells preserve column structure.
    let empty_cells = to_html("| | |\n|---|---|\n|||");
    assert!(count(&empty_cells, "<th></th>") == 2);
    assert!(count(&empty_cells, "<td></td>") == 2)
}

/// CRLF and lone CR line endings match LF identically in HTML and ANSI
#[test]
fn crlf_and_lone_cr_line_endings_match_lf_identically_in_html_and_ansi() {
    let lf = "# Title\n\nline1  \nline2\\\nline3\n\n`code\nspan`\n\n```rs\na\nb\n```\n\nSetext\n======\n\n| k | v |\n|:--|--:|\n| x | 1 |\n\n> q1\n> q2\n\n- i1\n- i2\n";
    let crlf = "# Title\r\n\r\nline1  \r\nline2\\\r\nline3\r\n\r\n`code\r\nspan`\r\n\r\n```rs\r\na\r\nb\r\n```\r\n\r\nSetext\r\n======\r\n\r\n| k | v |\r\n|:--|--:|\r\n| x | 1 |\r\n\r\n> q1\r\n> q2\r\n\r\n- i1\r\n- i2\r\n";
    let cr = "# Title\r\rline1  \rline2\\\rline3\r\r`code\rspan`\r\r```rs\ra\rb\r```\r\rSetext\r======\r\r| k | v |\r|:--|--:|\r| x | 1 |\r\r> q1\r> q2\r\r- i1\r- i2\r";
    let html_lf = to_html(lf);
    assert!(to_html(crlf) == html_lf);
    assert!(to_html(cr) == html_lf);
    assert!(!has(&html_lf, "\r"));
    assert!(has(&html_lf, "line1<br>\nline2<br>\nline3"));
    assert!(has(&html_lf, "<code>code span</code>"));
    let ansi_lf = to_ansi(lf, 50);
    assert!(to_ansi(crlf, 50) == ansi_lf);
    assert!(to_ansi(cr, 50) == ansi_lf);
    assert!(!has(&ansi_lf, "\r"))
}

/// GFM pipe tables preserve pipes inside backtick code spans and stay linear
#[test]
fn gfm_pipe_tables_preserve_pipes_inside_backtick_code_spans_and_stay_linear() {
    let basic = to_html("| `a|b` | c |\n|---|---|\n| 1 | 2 |");
    assert!(
        basic
            == "<table>\n<thead>\n<tr>\n<th><code>a|b</code></th>\n<th>c</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>1</td>\n<td>2</td>\n</tr>\n</tbody>\n</table>\n"
    );
    let dbl = to_html("| ``a | `b` | c`` | d |\n|---|---|\n| ``x|y`` | z |");
    assert!(
        has(&dbl, "<th><code>a | `b` | c</code></th>") && has(&dbl, "<td><code>x|y</code></td>")
    );
    let one = to_html("| `a|b` |\n|---|\n| `x|y` |");
    assert!(has(&one, "<th><code>a|b</code></th>") && has(&one, "<td><code>x|y</code></td>"));
    let bare = to_html("`a|b` | c\n---|---\n`x|y` | z");
    assert!(has(&bare, "<th><code>a|b</code></th>") && has(&bare, "<td><code>x|y</code></td>"));
    // Backslash inside code span does not escape its closing backtick.
    let trail_bs = to_html("| `a\\` | b |\n|---|---|\n| 1 | 2 |");
    assert!(has(&trail_bs, "<th><code>a\\</code></th>") && has(&trail_bs, "<th>b</th>"));
    // Escaped opening backtick does not start a code span, so `|` splits cells.
    let esc_tick = to_html("| \\`a|b\\` | c |\n|---|---|---|\n| 1 | 2 | 3 |");
    assert!(count(&esc_tick, "<th>") == 3);
    // Unmatched backtick stays literal and does not swallow the pipe.
    let unclosed = to_html("| `a | b |\n|---|---|\n| 1 | 2 |");
    assert!(has(&unclosed, "<th>`a</th>") && has(&unclosed, "<th>b</th>"));
    // A bare code span containing `|` is not a table header or continuation row.
    assert!(to_html("`a|b`\n---") == "<h2 id=\"ab\"><code>a|b</code></h2>\n");
    assert!(has(
        to_html("| a |\n|---|\n| 1 |\n`x|y`"),
        "</table>\n<p><code>x|y</code></p>\n"
    ));
    // 20k-char row with repeated backticks (2,000 paired spans across pipes) finishes under 4M steps.
    let adv = concat(repeat("| `a ", 4000), "\n|---|");
    assert!(html_within_25m(adv).len() > 20000)
}

/// duplicate heading ids disambiguate with -1, -2 and skip existing ids
#[test]
fn duplicate_heading_ids_disambiguate_with_1_2_and_skip_existing_ids() {
    assert!(
        to_html("# Hello\n# Hello")
            == "<h1 id=\"hello\">Hello</h1>\n<h1 id=\"hello-1\">Hello</h1>\n"
    );
    let three = to_html("# Hello\n## Hello\nHello\n===");
    assert!(has(&three, "<h1 id=\"hello\">Hello</h1>"));
    assert!(has(&three, "<h2 id=\"hello-1\">Hello</h2>"));
    assert!(has(&three, "<h1 id=\"hello-2\">Hello</h1>"));
    // Existing explicit slug `foo-1` is skipped when disambiguating the second `# Foo`.
    let col1 = to_html("# Foo\n# Foo 1\n# Foo");
    assert!(has(&col1, "<h1 id=\"foo\">Foo</h1>"));
    assert!(has(&col1, "<h1 id=\"foo-1\">Foo 1</h1>"));
    assert!(has(&col1, "<h1 id=\"foo-2\">Foo</h1>"));
    // Reverse order: generated `foo-1` forces later `# Foo 1` to `foo-1-1`.
    let col2 = to_html("# Foo\n# Foo\n# Foo 1");
    assert!(has(&col2, "<h1 id=\"foo\">Foo</h1>"));
    assert!(has(&col2, "<h1 id=\"foo-1\">Foo</h1>"));
    assert!(has(&col2, "<h1 id=\"foo-1-1\">Foo 1</h1>"));
    // Separate calls do not leak state, and heading_ids: false omits all ids.
    assert!(to_html("# Hello") == "<h1 id=\"hello\">Hello</h1>\n");
    assert!(
        to_html_with(
            "# Hello\n# Hello",
            Options {
                unsafe_html: false,
                heading_ids: false,
                ..Options::plain()
            }
        ) == "<h1>Hello</h1>\n<h1>Hello</h1>\n"
    );
    // HtmlStream preserves slug deduplication across chunks.
    let mut hs: HtmlStream = HtmlStream::new(Options::plain());
    assert!(hs.render("# Dup\n") == "<h1 id=\"dup\">Dup</h1>\n");
    assert!(hs.render("# Dup\n") == "<h1 id=\"dup-1\">Dup</h1>\n")
}

/// split_row_spans_ex fallback honors may_escape for pipes and backticks
#[test]
fn split_row_spans_ex_fallback_honors_may_escape_for_pipes_and_backticks() {
    let row_pipe: &[u8] = bytes_of(&"``a`` | b\\|c");
    let mut spans: Vec<Span> = vec![];
    split_row_spans_ex(row_pipe, 0usize, row_pipe.len(), false, &mut spans);
    assert!(spans.len() == 3usize);
    assert!(eq(spans[0].slice(row_pipe), "``a``"));
    assert!(eq(spans[1].slice(row_pipe), "b\\"));
    assert!(eq(spans[2].slice(row_pipe), "c"));

    split_row_spans_ex(row_pipe, 0usize, row_pipe.len(), true, &mut spans);
    assert!(spans.len() == 2usize);
    assert!(eq(spans[1].slice(row_pipe), "b\\|c"));

    let row_tick: &[u8] = bytes_of(&"``a`` | \\`b|c\\`");
    split_row_spans_ex(row_tick, 0usize, row_tick.len(), false, &mut spans);
    assert!(spans.len() == 2usize);
    assert!(eq(spans[1].slice(row_tick), "\\`b|c\\`"));

    split_row_spans_ex(row_tick, 0usize, row_tick.len(), true, &mut spans);
    assert!(spans.len() == 3usize)
}

/// blank quote line inside a list does not loosen enclosing lists
#[test]
fn blank_quote_line_inside_a_list_does_not_loosen_enclosing_lists() {
    let cm: Options = Options::commonmark();
    let gfm: Options = Options::gfm();
    let basic = "- > - quoted item\n  >\n- next item\n";
    let plain = "- > - quoted item\n- next item\n";
    let quoted = "<blockquote>\n<ul>\n<li>quoted item</li>\n</ul>\n</blockquote>\n";
    let tight_ul = format!("<ul>\n<li>\n{}</li>\n<li>next item</li>\n</ul>\n", quoted);
    let loose_ul = format!(
        "<ul>\n<li>\n{}</li>\n<li>\n<p>next item</p>\n</li>\n</ul>\n",
        quoted
    );

    // Blank `>` after an inner list closes with the quote (CommonMark §5.3).
    assert!(to_html_with(basic, cm) == tight_ul);
    assert!(to_html_with(basic, gfm) == tight_ul);
    let after = "- > - quoted item\n  >\n  after quote\n- next item\n";
    let after_want = format!(
        "<ul>\n<li>\n{}after quote</li>\n<li>next item</li>\n</ul>\n",
        quoted
    );
    assert!(to_html_with(after, cm) == after_want);

    // Inner blank `>` still loosens the inner list while keeping the outer list tight.
    let ql_a = "<li>\n<p>quoted item</p>\n</li>\n";
    let ql_b = "<li>\n<p>second quoted</p>\n</li>\n";
    let ql_box = format!("<blockquote>\n<ul>\n{}{}</ul>\n</blockquote>\n", ql_a, ql_b);
    let inner_loose = format!("<ul>\n<li>\n{}</li>\n<li>next item</li>\n</ul>\n", ql_box);
    let two_q = "- > - quoted item\n  >\n  > - second quoted\n- next item\n";
    let two_qb = "- > - quoted item\n  >\n  > \n  > - second quoted\n- next item\n";
    assert!(to_html_with(two_q, cm) == inner_loose);
    assert!(to_html_with(two_qb, cm) == inner_loose);

    // Real blank lines outside the quote (and nested lists without quotes) still loosen.
    assert!(to_html_with("- > - quoted item\n\n- next item\n", cm) == loose_ul);
    assert!(to_html_with("- > - quoted item\n  >\n\n- next item\n", cm) == loose_ul);
    let gap_after = format!("<ul>\n<li>\n{}<p>after quote</p>\n</li>\n</ul>\n", quoted);
    assert!(to_html_with("- > - quoted item\n\n  after quote\n", cm) == gap_after);
    let inner_ul = "<ul>\n<li>inner item</li>\n</ul>\n";
    let nested_want = format!(
        "<ul>\n<li>\n{}</li>\n<li>\n<p>next item</p>\n</li>\n</ul>\n",
        inner_ul
    );
    assert!(to_html_with("- - inner item\n\n- next item\n", cm) == nested_want);

    // Deeper alternating nesting, quote-scoped blanks and partial quote closes.
    let deep = "- > - > - deep\n  >   >\n  > - mid\n- outer\n";
    let deep_in = "<blockquote>\n<ul>\n<li>deep</li>\n</ul>\n</blockquote>\n";
    let deep_ul = format!("<ul>\n<li>\n{}</li>\n<li>mid</li>\n</ul>\n", deep_in);
    let deep_mid = format!("<blockquote>\n{}</blockquote>\n", deep_ul);
    assert!(
        to_html_with(deep, cm) == format!("<ul>\n<li>\n{}</li>\n<li>outer</li>\n</ul>\n", deep_mid)
    );
    let mid_gap = "- > - > - deep\n  >\n  > - mid\n- outer\n";
    let mid_ul = format!(
        "<ul>\n<li>\n{}</li>\n<li>\n<p>mid</p>\n</li>\n</ul>\n",
        deep_in
    );
    let mid_box = format!("<blockquote>\n{}</blockquote>\n", mid_ul);
    assert!(
        to_html_with(mid_gap, cm)
            == format!("<ul>\n<li>\n{}</li>\n<li>outer</li>\n</ul>\n", mid_box)
    );
    let partial = "- > > - deep\n  > >\n  > - next in outer quote\n- next outer\n";
    let part_next = "<ul>\n<li>next in outer quote</li>\n</ul>\n";
    let part_box = format!("<blockquote>\n{}{}</blockquote>\n", deep_in, part_next);
    let part_want = format!(
        "<ul>\n<li>\n{}</li>\n<li>next outer</li>\n</ul>\n",
        part_box
    );
    assert!(to_html_with(partial, cm) == part_want);

    // Trailing blank inside quoted indented code cannot leak past the closing quote.
    let code_pre = "<pre><code>code\n</code></pre>\n";
    let code_box = format!("<blockquote>\n{}</blockquote>\n", code_pre);
    let code_li = format!(
        "<blockquote>\n<ul>\n<li>\n{}</li>\n</ul>\n</blockquote>\n",
        code_pre
    );
    let code_want = format!("<ul>\n<li>\n{}</li>\n<li>next item</li>\n</ul>\n", code_box);
    let code_li_want = format!("<ul>\n<li>\n{}</li>\n<li>next item</li>\n</ul>\n", code_li);
    assert!(to_html_with("- >     code\n  >\n- next item\n", cm) == code_want);
    assert!(to_html_with("- > -     code\n  >\n- next item\n", cm) == code_li_want);
    let code_after = format!("<ul>\n<li>\n{}after quote</li>\n</ul>\n", code_box);
    assert!(to_html_with("- >     code\n  >\n  after quote\n", cm) == code_after);

    // Top-level quote controls.
    let top_loose = "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n";
    assert!(
        to_html_with("> - a\n>\n> - b\n", cm)
            == format!("<blockquote>\n{}</blockquote>\n", top_loose)
    );
    let top_split = "<blockquote>\n<ul>\n<li>a</li>\n</ul>\n</blockquote>\n";
    assert!(
        to_html_with("> - a\n>\n- b\n", cm) == format!("{}<ul>\n<li>b</li>\n</ul>\n", top_split)
    );

    // ANSI and 1-byte chunked EventStream parity (tightness and source offsets).
    let ansi_basic = render_text(basic, Renderer::ansi(80, Flavor::Gfm));
    assert!(ansi_basic == render_text(plain, Renderer::ansi(80, Flavor::Gfm)));
    let full: usize = basic.len();
    let trace = stream_events_trace(basic, Flavor::CommonMark, 1);
    assert!(trace == stream_events_trace(basic, Flavor::CommonMark, full));
    assert!(trace == stream_events_trace(plain, Flavor::CommonMark, 1));
    assert!(source_trace(basic, Flavor::Gfm, 1) == source_trace(basic, Flavor::Gfm, full))
}
