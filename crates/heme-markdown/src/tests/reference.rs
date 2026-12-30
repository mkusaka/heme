//! `pkg/md/reference_tests.blood`.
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
use crate::tests_render_ansi::*;

pub(crate) fn common(src: &str) -> Str {
let mut opts = Options::commonmark();
opts.unsafe_html = true;
to_html_with(src, opts)
}

#[test]
fn unicode_reference_labels_fold_before_lookup_but_escapes_are_literal() {
rt::testing::check(|| {
let defs = "[SS]: /sharp\n[ΑΓΩ]: /φου\n[ffi]: /ligature\n[foo!]: /plain\n";
let text = "[ẞ] [αγω] [ﬃ] [a][foo\\!]\n\n";
assert_eq!(&*common(&rt::text(&[&text, &defs])), "<p><a href=\"/sharp\">ẞ</a> <a href=\"/%CF%86%CE%BF%CF%85\">αγω</a> <a href=\"/ligature\">ﬃ</a> [a][foo!]</p>\n");
assert_eq!(&*common("[Foo   BAR]: /url\n\n[b][foo\n  bar]"), "<p><a href=\"/url\">b</a></p>\n");
Ok(())
});
}

#[test]
fn reference_lookup_gives_an_explicit_second_label_precedence_over_shortcuts() {
rt::testing::check(|| {
assert_eq!(&*common("[foo][bar][baz]\n\n[baz]: /1\n[foo]: /2"), "<p>[foo]<a href=\"/1\">bar</a></p>\n");
assert_eq!(&*common("[*foo*][]\n\n[*foo*]: /1\n[*foo*]: /2"), "<p><a href=\"/1\"><em>foo</em></a></p>\n");
assert_eq!(&*common("![a [b]][id]\n\n[id]: <i p> 'title'"), "<p><img src=\"i%20p\" alt=\"a [b]\" title=\"title\" /></p>\n");
assert_eq!(&*common("[x][a\\]]\n\n[a\\]]: <>"), "<p><a href=\"\">x</a></p>\n");
Ok(())
});
}

#[test]
fn definitions_belong_to_leading_paragraph_lines_even_inside_containers() {
rt::testing::check(|| {
assert_eq!(&*common("[a]\n\n> [a]: /first\n\n[a]: /second"), "<p><a href=\"/first\">a</a></p>\n<blockquote>\n</blockquote>\n");
assert_eq!(&*common("x\n[a]: /url\n\n[a]"), "<p>x\n[a]: /url</p>\n<p>[a]</p>\n");
assert_eq!(&*common("[a]: /url\n---\n[a]"), "<hr />\n<p><a href=\"/url\">a</a></p>\n");
assert_eq!(&*common("[a]: /url\nname\n===\n[a]"), "<h1>name</h1>\n<p><a href=\"/url\">a</a></p>\n");
assert_eq!(&*common("    [a]: /u\n\n[a]"), "<pre><code>[a]: /u\n</code></pre>\n<p>[a]</p>\n");
Ok(())
});
}

#[test]
fn a_title_can_continue_a_definition_or_fail_on_the_following_line() {
rt::testing::check(|| {
assert_eq!(&*common("[foo]:\r\n <my url>\r\n 'part 1\r\npart 2'\r\n\r\n[foo]"), "<p><a href=\"my%20url\" title=\"part 1\npart 2\">foo</a></p>\n");
assert_eq!(&*common("[a]: /u\n\"title\" junk\n[a]"), "<p>&quot;title&quot; junk\n<a href=\"/u\">a</a></p>\n");
assert_eq!(&*common("[a]: /u \"title\" junk\n[a]"), "<p>[a]: /u &quot;title&quot; junk\n[a]</p>\n");
assert!(!has(&common("[a]: /u 'title\n\nanother paragraph'\n\n[a]"), "<a "));
assert_eq!(&*common("[a]: my_(u) \"ok &amp; yes\"\n\n[a]"), "<p><a href=\"my_(u)\" title=\"ok &amp; yes\">a</a></p>\n");
Ok(())
});
}

#[test]
fn the_999_character_limit_counts_source_scalars_not_utf_8_bytes() {
rt::testing::check(|| {
let limit = rt::text::repeat("字", 999);
assert_eq!(&*common(&rt::text(&[&"[ok][", &limit, &"]\n\n[", &limit, &"]: /u"])), "<p><a href=\"/u\">ok</a></p>\n");
assert!(!has(&common(&rt::text(&[&"[no][", &limit, &"字]\n\n[", &limit, &"字]: /u"])), "<a "));
assert!(!has(&common("[]\n\n[]: /u"), "<a "));
assert!(!has(&common("[ \n ]\n\n[ \n ]: /u"), "<a "));
Ok(())
});
}

#[test]
fn chunk_boundaries_do_not_commit_a_reference_before_its_definition() {
rt::testing::check(|| {
let mut hs = HtmlStream::new(Options::commonmark());
assert_eq!(&*hs.render("ready\n\n[early]\r"), "<p>ready</p>\n");
assert_eq!(&*hs.render("\n\r\n# Next\n\n"), "");
assert_eq!(&*hs.render("> [EARLY]: /target\n"), "");
assert_eq!(&*hs.finish(), "<p><a href=\"/target\">early</a></p>\n<h1>Next</h1>\n<blockquote>\n</blockquote>\n");
assert_eq!(&*hs.finish(), "");
assert_eq!(&*to_html_with("[bad]\n\n[bad]: javascript&#58;alert(1)", Options::commonmark()), "<p>bad</p>\n");
Ok(())
});
}

#[test]
fn bracket_scope_isolates_emphasis_image_alt_and_raw_tag_attributes() {
rt::testing::check(|| {
assert_eq!(&*common("*[foo*](/uri)"), "<p>*<a href=\"/uri\">foo*</a></p>\n");
assert_eq!(&*common("[foo *bar] baz*"), "<p>[foo <em>bar] baz</em></p>\n");
assert_eq!(&*common("[foo <bar attr=\"](baz)\">"), "<p>[foo <bar attr=\"](baz)\"></p>\n");
assert_eq!(&*common("![foo\n**bar** <i>x</i>](/i)"), "<p><img src=\"/i\" alt=\"foo bar &lt;i&gt;x&lt;/i&gt;\" /></p>\n");
Ok(())
});
}

#[test]
fn a_mixed_script_delimiter_uses_unicode_symbol_and_space_classes() {
rt::testing::check(|| {
assert_eq!(&*common("* a * *€*bravo."), "<p>* a * *€*bravo.</p>\n");
assert_eq!(&*common("「_字_」"), "<p>「<em>字</em>」</p>\n");
Ok(())
});
}

#[test]
fn empty_link_titles_are_distinct_from_absent_titles() {
rt::testing::check(|| {
assert_eq!(&*common("[a](a '') [b](b)"), "<p><a href=\"a\" title=\"\">a</a> <a href=\"b\">b</a></p>\n");
assert_eq!(&*common("![pic][x]\n\n[x]: /i ()"), "<p><img src=\"/i\" alt=\"pic\" title=\"\" /></p>\n");
assert_eq!(&*common("[a ![x [b](v)](y)](z)"), "<p>[a <img src=\"y\" alt=\"x b\" />](z)</p>\n");
Ok(())
});
}

#[test]
fn complete_inline_links_stream_while_possible_references_wait() {
rt::testing::check(|| {
let mut hs = HtmlStream::new(Options::commonmark());
assert_eq!(&*hs.render("[label](a(b))\n\n"), "<p><a href=\"a(b)\">label</a></p>\n");
assert_eq!(&*hs.render("[ref](oops\n\n\\[x]([ref])\n\n"), "");
assert_eq!(&*hs.render("[ref]: /late\n"), "");
assert_eq!(&*hs.finish(), "<p><a href=\"/late\">ref</a>(oops</p>\n<p>[x](<a href=\"/late\">ref</a>)</p>\n");
Ok(())
});
}

pub(crate) fn render_indexed(src: &str, mut r: Renderer) -> Str {
let input = src.as_bytes();
let mut out: Vec<u8> = Vec::with_capacity(input.len() + 64);
let point = begin_index(&mut r);
r.feed(input, &mut out);
rewind(&mut r, point);
r.feed(input, &mut out);
r.finish_into(&mut out);
rt::vec_::into_str_lossy(out)
}

pub(crate) fn render_streamed(src: &str, mut r: Renderer, chunk: u64) -> Str {
let input = src.as_bytes();
let mut out: Vec<u8> = Vec::with_capacity(input.len() + 64);
let mut at: u64 = 0;
while at < input.len() as u64 {
let end = (at + chunk).min(input.len() as u64);
r.feed(&input[at as usize..end as usize], &mut out);
at = end;
}
r.finish_into(&mut out);
rt::vec_::into_str_lossy(out)
}

#[test]
fn titled_inline_links_stream_without_deferring_and_match_indexed_html_and_ansi() {
rt::testing::check(|| {
// Complete titled links stream immediately in both HTML and ANSI.
let mut hr = Renderer::html(Options::gfm());
let mut hout: Vec<u8> = Vec::with_capacity(256);
hr.feed(b"[a](u \"t\") [a](u 't') [a](u (t))\n\n", &mut hout);
assert!(hr.deferred_bytes() == 0 && rt::vec_::into_str_lossy(hout) == "<p><a href=\"u\" title=\"t\">a</a> <a href=\"u\" title=\"t\">a</a> <a href=\"u\" title=\"t\">a</a></p>\n");
let mut ar = Renderer::ansi(80, Flavor::Gfm);
let mut aout: Vec<u8> = Vec::with_capacity(256);
ar.feed(b"[a](u \"t\")\n\n", &mut aout);
assert!(ar.deferred_bytes() == 0 && !(&aout).is_empty());
// Unclosed title and bracket-in-title after escaped opener still defer until EOF.
let deferred: [Str; 3] = [Str::lit("[a](u \"t\"\n\n"), Str::lit("[a](u \"t\n\n"), Str::lit("\\[a](u \"[b]\")\n\n")];
for prefix in deferred.iter() {
let mut dr = Renderer::html(Options::gfm());
let mut dout: Vec<u8> = Vec::with_capacity(64);
dr.feed(prefix.as_bytes(), &mut dout);
assert!(dr.deferred_bytes() > 0 && (&dout).is_empty());
}
let cases: [Str; 7] = [Str::lit("[a](u \"t\")\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("[a](u 't')\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("[a](u (t))\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("[a](u \"t\"\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("\\[a](u \"[b]\")\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("[a](u \"t\")\n\n[a](u \"t\n\n\\[a](u \"[b]\")\n\n[a]: /ref\n[b]: /ref2\n"), Str::lit("[a](<u v> \"t\\\"x\" )\n\n[a]: /ref\n")];
for doc in cases.iter() {
let want_html = render_indexed(doc, Renderer::html(Options::gfm()));
let want_ansi = render_indexed(doc, Renderer::ansi(80, Flavor::Gfm));
assert_eq!(&*to_html_with(doc, Options::gfm()), &*want_html);
assert_eq!(&*render_streamed(doc, Renderer::html(Options::gfm()), 7), &*want_html);
assert_eq!(&*render_streamed(doc, Renderer::ansi(80, Flavor::Gfm), 7), &*want_ansi);
}
Ok(())
});
}

#[test]
fn nested_labels_keep_only_the_outer_image_target_and_preserve_adjacent_text() {
rt::testing::check(|| {
assert_eq!(&*common("![![a](u)](v \"t\")"), "<p><img src=\"v\" alt=\"a\" title=\"t\" /></p>\n");
assert_eq!(&*common("![![a](u) b](v)"), "<p><img src=\"v\" alt=\"a b\" /></p>\n");
assert_eq!(&*common("[[a](u)](v)"), "<p>[<a href=\"u\">a</a>](v)</p>\n");
assert_eq!(&*common("\\[x]([ref])\n\n[ref]: /late"), "<p>[x](<a href=\"/late\">ref</a>)</p>\n");
Ok(())
});
}

#[test]
fn reference_definitions_reject_form_feed_and_multiple_line_endings_after_colon() {
rt::testing::check(|| {
assert_eq!(&*common("[a]:\x0c/u\n\n[a]"), "<p>[a]:\x0c/u</p>\n<p>[a]</p>\n");
assert_eq!(&*common("[a]:\n\x0c\n/u\n\n[a]"), "<p>[a]:\n\n/u</p>\n<p>[a]</p>\n");
assert_eq!(&*common("[a]:\n\n/u\n\n[a]"), "<p>[a]:</p>\n<p>/u</p>\n<p>[a]</p>\n");
assert_eq!(&*common("[a]: \t\n\t /u\n\n[a]"), "<p><a href=\"/u\">a</a></p>\n");
let bad_cases: [Str; 5] = [Str::lit("[a]:\x0c/u"), Str::lit("[a]:\n\x0c\n/u"), Str::lit("[a]:\n\n/u"), Str::lit("[a]:\r\n\r\n/u"), Str::lit("[a]:\r\r/u")];
for src in bad_cases.iter() {
let mut refs = ref_book_new();
assert!(ref_prefix(src.as_bytes(), &mut refs) == 0 && refs.map.len() == 0);
}
let mut ok_refs = ref_book_new();
assert!(ref_prefix(b"[a]:\r\n  /u", &mut ok_refs) == 10 && ok_refs.map.len() == 1);
Ok(())
});
}

#[test]
fn thematic_break_after_reference_definitions_matches_rule_and_span_semantics() {
rt::testing::check(|| {
let rules: [Str; 9] = [Str::lit("[pear]: /pear\n---\n"), Str::lit("[pear]: /pear\n---"), Str::lit("[pear]: /pear\r\n---\r\n"), Str::lit("[a]: /a\n[b]: /b\n---\n"), Str::lit("[pear]: /pear\n---   \n"), Str::lit("[pear]: /pear\n---\t \n"), Str::lit("[pear]: /pear\n-----\n"), Str::lit("[pear]: /pear\n   ---\n"), Str::lit("[pear]: /pear\n\"title\"\n---\n")];
for src in rules.iter() {
assert_eq!(&*common(src), "<hr />\n");
assert_eq!(&*to_html_with(src, Options::gfm()), "<hr />\n");
assert_eq!(&*to_html(src), "<hr>\n");
}
assert_eq!(&*common("[pear]: /pear\n---\nfoo\n"), "<hr />\n<p>foo</p>\n");
let fwd = "<p><a href=\"/pear\">pear</a></p>\n<hr />\n";
assert_eq!(&*common("[pear]\n\n[pear]: /pear\n---\n"), AsRef::<str>::as_ref(&fwd));
assert_eq!(&*common("[pear]: /pear\n===\n"), "<p>===</p>\n");
assert_eq!(&*common("[pear]: /pear\n-\n"), "<p>-</p>\n");
assert_eq!(&*common("[pear]: /pear\n--\n"), "<p>--</p>\n");
assert_eq!(&*common("[pear]: /pear\n    ---\n"), "<p>---</p>\n");
assert_eq!(&*common("foo\n[pear]: /pear\n---\n"), "<h2>foo\n[pear]: /pear</h2>\n");
assert_eq!(&*common("[pear]: /pear\nbar\n---\n"), "<h2>bar</h2>\n");
assert_eq!(&*common("[ref]: /u\r\nSub\r\n---\r\n"), "<h2>Sub</h2>\n");
assert_eq!(&*common("> [pear]: /pear\n> ---\n"), "<blockquote>\n<hr />\n</blockquote>\n");
let list_rule = "<ul>\n<li>\n<hr />\n</li>\n</ul>\n";
assert_eq!(&*common("- [pear]: /pear\n  ---\n"), &*common("- [pear]: /pear\n  ***\n"));
assert_eq!(&*common("- [pear]: /pear\n  ---\n"), AsRef::<str>::as_ref(&list_rule));
assert_eq!(&*common("- [pear]: /pear\n\t---\n"), AsRef::<str>::as_ref(&list_rule));
assert_eq!(&*common("- [pear]: /pear\n---\n"), "<ul>\n<li></li>\n</ul>\n<hr />\n");
let tbl = "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n</tr>\n</thead>\n</table>\n";
assert_eq!(&*to_html_with("[a]: /a\n| a | b |\n| --- | --- |\n", Options::gfm()), AsRef::<str>::as_ref(&tbl));
let span_pairs: [(Str, Str); 6] = [(Str::lit("[pear]: /pear\n---\n"), Str::lit("[pear]: /pear\n***\n")), (Str::lit("[pear]: /pear\n---"), Str::lit("[pear]: /pear\n***")), (Str::lit("[pear]: /pear\r\n   ---\r\n"), Str::lit("[pear]: /pear\r\n   ***\r\n")), (Str::lit("> [pear]: /pear\n> ---\n"), Str::lit("> [pear]: /pear\n> ***\n")), (Str::lit("- [pear]: /pear\n  ---\n"), Str::lit("- [pear]: /pear\n  ***\n")), (Str::lit("[pear]\n\n[pear]: /pear\n---\n"), Str::lit("[pear]\n\n[pear]: /pear\n***\n"))];
for pair in span_pairs.iter() {
let (dash, star) = pair;
assert_eq!(&*source_trace(dash, Flavor::CommonMark, 64), &*source_trace(star, Flavor::CommonMark, 64));
assert_eq!(&*source_trace(dash, Flavor::CommonMark, 1), &*source_trace(star, Flavor::CommonMark, 1));
let want_ansi = render_text(star, Renderer::ansi(80, Flavor::Gfm));
assert_eq!(&*render_text(dash, Renderer::ansi(80, Flavor::Gfm)), &*want_ansi);
}
Ok(())
});
}

#[test]
fn reference_book_deduplicates_long_ascii_and_folded_non_ascii_labels_in_first_wins_order() {
rt::testing::check(|| {
let long_a = "this-reference-label-exceeds-twenty-three-bytes-inline";
let long_b = "THIS-REFERENCE-LABEL-EXCEEDS-TWENTY-THREE-BYTES-INLINE";
let defs = rt::text(&[&"[", &long_a, &"]: /first\n[", &long_b, &"]: /second\n[Straße]: /de1\n[STRASSE]: /de2\n\n"]);
let src = rt::text(&[&defs, &"[", &long_a, &"], [", &long_b, &"], [STRASSE], and [Straße]\n"]);
let html = to_html_with(&src, Options::commonmark());
assert_eq!(rt::text::count(&html, "href=\"/first\""), 2);
assert!(!html.contains("/second"));
assert_eq!(rt::text::count(&html, "href=\"/de1\""), 2);
assert!(!html.contains("/de2"));
// Colliding heading slugs longer than 23 bytes exercise write_unique_slug_attr/generated_slug.
let h = "this-heading-slug-exceeds-twenty-three-bytes";
let sh = to_html(&rt::text(&[&"# ", &h, &"\n# ", &h, &"\n# ", &h, &"-1\n"]));
assert!(sh.contains(&*rt::text(&[&"id=\"", &h, &"\""])));
assert!(sh.contains(&*rt::text(&[&"id=\"", &h, &"-1\""])));
assert!(sh.contains(&*rt::text(&[&"id=\"", &h, &"-1-1\""])));
Ok(())
});
}
