//! `pkg/md/gfm_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_block::*;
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

pub(crate) fn github(src: &str) -> Str {
let mut opts = Options::gfm();
opts.unsafe_html = true;
to_html_with(src, opts)
}

#[test]
fn commonmark_and_gfm_can_read_the_same_text_with_different_extensions() {
rt::testing::check(|| {
let src = "~~gone~~ www.example.org\n\n- [x] done";
assert_eq!(&*common(src), "<p>~~gone~~ www.example.org</p>\n<ul>\n<li>[x] done</li>\n</ul>\n");
assert_eq!(&*github(src), "<p><del>gone</del> <a href=\"http://www.example.org\">www.example.org</a></p>\n<ul>\n<li><input checked=\"\" disabled=\"\" type=\"checkbox\"> done</li>\n</ul>\n");
assert_eq!(&*github("x <title>ok</title> <b>hi</b>"), "<p>x &lt;title>ok&lt;/title> <b>hi</b></p>\n");
assert_eq!(&*github("<div>\n<script\x0c>alert(1)</script\x0c>\n"), "<div>\n&lt;script\x0c>alert(1)&lt;/script\x0c>\n");
assert_eq!(&*github("<div>\n<SCRIPT\x0csrc=x></SCRIPT\x0c>\n"), "<div>\n&lt;SCRIPT\x0csrc=x>&lt;/SCRIPT\x0c>\n");
assert_eq!(&*github("<div>\n<scriptx></scriptx>\n"), "<div>\n<scriptx></scriptx>\n");
assert_eq!(&*common("<div>\n<script\x0c>alert(1)</script\x0c>\n"), "<div>\n<script\x0c>alert(1)</script\x0c>\n");
assert_eq!(&*to_html_with("<div>\n<script\x0c>x</script\x0c>\n", Options::gfm()), "<p>&lt;div&gt;\n&lt;script\x0c&gt;x&lt;/script\x0c&gt;</p>\n");
assert_eq!(&*github("<script\x0c>alert(1)</script\x0c>"), "<p>&lt;script\x0c&gt;alert(1)&lt;/script\x0c&gt;</p>\n");
Ok(())
});
}

#[test]
fn gfm_autolinks_exclude_alphanumeric_entity_like_suffixes_only() {
rt::testing::check(|| {
assert_eq!(&*github("www.example.org/x&sup2;"), "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>²</p>\n");
assert_eq!(&*github("https://example.org/x&sup2;"), "<p><a href=\"https://example.org/x\">https://example.org/x</a>²</p>\n");
assert_eq!(&*github("www.example.org/a&123;"), "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;123;</p>\n");
assert_eq!(&*github("www.example.org/a&A1;."), "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;A1;.</p>\n");
assert_eq!(&*github("www.example.org/a&;"), "<p><a href=\"http://www.example.org/a&amp;;\">www.example.org/a&amp;;</a></p>\n");
assert_eq!(&*github("www.example.org/a&1_2;"), "<p><a href=\"http://www.example.org/a&amp;1_2;\">www.example.org/a&amp;1_2;</a></p>\n");
assert_eq!(&*github("www.example.org/a&#123;"), "<p><a href=\"http://www.example.org/a&amp;#123;\">www.example.org/a&amp;#123;</a></p>\n");
assert_eq!(&*github("www.example.org/?a=1&b=2;"), "<p><a href=\"http://www.example.org/?a=1&amp;b=2;\">www.example.org/?a=1&amp;b=2;</a></p>\n");
assert_eq!(&*github("www.example.org;"), "<p><a href=\"http://www.example.org;\">www.example.org;</a></p>\n");
assert_eq!(&*github("www.example.org/x&frac12;"), "<p><a href=\"http://www.example.org/x\">www.example.org/x</a>½</p>\n");
assert_eq!(&*github("www.example.org/a&AMP;"), "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;</p>\n");
Ok(())
});
}

#[test]
fn gfm_links_trim_punctuation_not_balanced_parentheses_and_skip_markup() {
rt::testing::check(|| {
assert_eq!(&*github("(www.example.org/a(b))."), "<p>(<a href=\"http://www.example.org/a(b)\">www.example.org/a(b)</a>).</p>\n");
assert_eq!(&*github("www.example.org/a&name;"), "<p><a href=\"http://www.example.org/a\">www.example.org/a</a>&amp;name;</p>\n");
assert_eq!(&*github("`www.example.org` [x](https://example.org)"), "<p><code>www.example.org</code> <a href=\"https://example.org\">x</a></p>\n");
assert_eq!(&*github("a.b-c_d@a.b."), "<p><a href=\"mailto:a.b-c_d@a.b\">a.b-c_d@a.b</a>.</p>\n");
assert_eq!(&*github("xmpp:scyther@pokemon.com/message."), "<p><a href=\"xmpp:scyther@pokemon.com/message\">xmpp:scyther@pokemon.com/message</a>.</p>\n");
assert_eq!(&*github("xmpp:a@b.c/a.b"), "<p><a href=\"xmpp:a@b.c/a.b\">xmpp:a@b.c/a.b</a></p>\n");
assert!(!has(&github("xwww.example.org www.bad_name.org a.b@a.b- http://"), "<a "));
assert!(!has(&common("<a@b.> <a@-b> <a@b->"), "<a "));
assert_eq!(&*github("ftp://foo.bar"), "<p><a href=\"ftp://foo.bar\">ftp://foo.bar</a></p>\n");
Ok(())
});
}

#[test]
fn gfm_tables_accept_a_single_cell_body_line_until_another_block_starts() {
rt::testing::check(|| {
let h = github("| a | b |\n| :- | -: |\nbar\n> baz");
assert!(has(&h, "<th align=\"left\">a</th>\n<th align=\"right\">b</th>"));
assert!(has(&h, "<td align=\"left\">bar</td>\n<td align=\"right\"></td>"));
assert!(has(&h, "</table>\n<blockquote>\n<p>baz</p>"));
assert!(!has(&common("a | b\n- | -\n1 | 2"), "<table>"));
Ok(())
});
}

#[test]
fn a_bare_url_probe_inside_adjacent_link_destinations_never_scans_the_remaining_path() {
rt::testing::check(|| {
let doc = rt::text::repeat("[x](https://a.b)", 12000);
assert_eq!(count(&github(&doc), "<a href=\"https://a.b\">x</a>"), 12000);
Ok(())
});
}

#[test]
fn gfm_auto_links_respect_bracket_scope_matched_markers_and_email_protocols() {
rt::testing::check(|| {
assert_eq!(&*github("[see www.a.b](url)"), "<p><a href=\"url\">see www.a.b</a></p>\n");
assert_eq!(&*github("~a~ ~~b~~ ~~~c~~~"), "<p><del>a</del> <del>b</del> ~~~c~~~</p>\n");
assert_eq!(&*github("_www.foo.bar_"), "<p><em><a href=\"http://www.foo.bar\">www.foo.bar</a></em></p>\n");
assert_eq!(&*github("mailto:abc@a.b."), "<p><a href=\"mailto:abc@a.b\">mailto:abc@a.b</a>.</p>\n");
assert_eq!(&*github("xmpp:a@b.c/message"), "<p><a href=\"xmpp:a@b.c/message\">xmpp:a@b.c/message</a></p>\n");
assert_eq!(&*github("xmpp:a@b.c/chat@d.e/next"), "<p><a href=\"xmpp:a@b.c/chat@d.e\">xmpp:a@b.c/chat@d.e</a>/next</p>\n");
assert!(!has(&to_html_with("xmpp:a@b.c/message", Options::gfm()), "href="));
Ok(())
});
}

#[test]
fn the_last_line_of_prose_can_become_the_header_failed_splits_leave_it_intact() {
rt::testing::check(|| {
let prose = "first\nsecond\na | b\n";
let html = github(&rt::text(&[&prose, &"--- | ---\nx | y"]));
assert!(has(&html, "<p>first\nsecond</p>\n<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>"));
assert_eq!(&*github(&rt::text(&[&prose, &"--- | nope"])), "<p>first\nsecond\na | b\n--- | nope</p>\n");
Ok(())
});
}

#[test]
fn gfm_suppresses_only_directly_nested_strong_tags() {
rt::testing::check(|| {
assert_eq!(&*common("****x****"), "<p><strong><strong>x</strong></strong></p>\n");
assert_eq!(&*github("**a **b** c**"), "<p><strong>a b c</strong></p>\n");
assert_eq!(&*github("****x****"), "<p><strong>x</strong></p>\n");
assert_eq!(&*github("**a [**b**](u) c**"), "<p><strong>a <a href=\"u\"><strong>b</strong></a> c</strong></p>\n");
Ok(())
});
}

#[test]
fn a_www_host_can_start_at_the_end_of_either_simd_lane() {
rt::testing::check(|| {
let short = rt::text::repeat("x", 14);
let long = rt::text::repeat("x", 62);
let link = "<a href=\"http://www.a.b\">www.a.b</a>";
assert_eq!(&*github(&rt::text(&[&short, &" www.a.b"])), &*rt::text(&[&"<p>", &short, &" ", &link, &"</p>\n"]));
assert_eq!(&*github(&rt::text(&[&long, &" www.a.b"])), &*rt::text(&[&"<p>", &long, &" ", &link, &"</p>\n"]));
Ok(())
});
}

#[test]
fn lazy_autolink_probe_raw_scan_sentinel_table_cell_fast_paths_and_lf_crlf_span_coalescing() {
rt::testing::check(|| {
// Lazy autolink probe suppresses autolinks inside link targets, images, and code spans,
// while still resolving bare URLs, mailto, and www after skipped or non-matching probes.
assert_eq!(&*github("[x](https://a.b) and [y](https://c.d)"), "<p><a href=\"https://a.b\">x</a> and <a href=\"https://c.d\">y</a></p>\n");
assert_eq!(&*github("![i](https://a.b/i.png) https://c.d"), "<p><img src=\"https://a.b/i.png\" alt=\"i\" /> <a href=\"https://c.d\">https://c.d</a></p>\n");
assert_eq!(&*github("`https://a.b` &notmailto: mailto:u@e.co www.x.y"), "<p><code>https://a.b</code> &amp;notmailto: <a href=\"mailto:u@e.co\">mailto:u@e.co</a> <a href=\"http://www.x.y\">www.x.y</a></p>\n");
assert_eq!(&*github("[unclosed https://a.b and word with w"), "<p>[unclosed https://a.b and word with w</p>\n");
assert_eq!(&*github("[closed] https://a.b"), "<p>[closed] <a href=\"https://a.b\">https://a.b</a></p>\n");
assert_eq!(&*github("[a][r] https://a.b\n\n[r]: https://r.io"), "<p><a href=\"https://r.io\">a</a> <a href=\"https://a.b\">https://a.b</a></p>\n");
// RawScan u64 sentinel handles repeated unclosed comments, PIs, CDATA, and quoted attributes.
let raw_in = "x <!-- a <!-- b <? c <? d <![CDATA[ e <a x=\"y <b z='w";
assert!(!has(&common(raw_in), "<!--") && has(&common(raw_in), "&lt;!--"));
assert!(has(&common("x <!-- ok --> after"), "<!-- ok -->"));
// Strong and code cell fast paths (including single 'w' non-www, edge widths, and unicode flank).
let tbl = "| a | b | c | d |\n|---|---|---|---|\n| word | `x` | **bold** | **(p)** |\n| ** a ** | **a_b** | `a<b` | w |\n";
let th = github(tbl);
assert!(has(&th, "<td>word</td>\n<td><code>x</code></td>\n<td><strong>bold</strong></td>\n<td><strong>(p)</strong></td>\n"));
assert!(has(&th, "<td>** a **</td>\n<td><strong>a_b</strong></td>"));
assert!(has(&th, "<td><code>a&lt;b</code></td>\n<td>w</td>\n"));
// Unicode flanking fast paths across CJK, Cyrillic, Latin-1 letters vs punctuation (guillemets,
// CJK brackets, en/em dashes, multiplication/division signs, NBSP).
assert_eq!(&*common("a*中*b"), "<p>a<em>中</em>b</p>\n");
assert_eq!(&*common("a_中_b"), "<p>a_中_b</p>\n");
assert_eq!(&*common("中_a_中"), "<p>中_a_中</p>\n");
assert_eq!(&*common("×_a_×"), "<p>×<em>a</em>×</p>\n");
assert_eq!(&*common("÷_a_÷"), "<p>÷<em>a</em>÷</p>\n");
assert_eq!(&*common("«_a_»"), "<p>«<em>a</em>»</p>\n");
assert_eq!(&*common("「_a_」"), "<p>「<em>a</em>」</p>\n");
assert_eq!(&*common("—_a_—"), "<p>—<em>a</em>—</p>\n");
assert_eq!(&*common("a\u{00a0}_b_\u{00a0}c"), "<p>a\u{00a0}<em>b</em>\u{00a0}c</p>\n");
// Staged inline HTML output across >256-byte buffer boundary matches exact markup.
let rep = rt::text::repeat("*e* `c` [l](/u) **s** ", 20);
let rh = github(&rep);
assert!(count(&rh, "<em>e</em>") == 20 && count(&rh, "<code>c</code>") == 20);
assert!(count(&rh, "<a href=\"/u\">l</a>") == 20 && count(&rh, "<strong>s</strong>") == 20);
// EventStream source spans stay exact under LF coalescing and CRLF fallback.
parse_events("alpha\nbeta\n", Flavor::Gfm, |batch, _| {
assert!(matches!(batch.events[0], Block::Para { text, .. } if batch.source_span(text) == (Span { start: 0, end: 10 })));
});
parse_events("- alpha\r\n  beta\r\n", Flavor::Gfm, |batch, _| {
let mut found: bool = false;
for &ev in batch.events.iter() {
if let Block::Para { text, .. } = ev {
assert!(batch.source_span(text) == (Span { start: 2, end: 15 }));
found = true;
}
}
assert!(found);
});
Ok(())
});
}

pub(crate) fn feed_gfm_bytes(bs: &[u8]) -> Str {
let mut opts = Options::gfm();
opts.unsafe_html = true;
let mut r = Renderer::html(opts);
let mut o: Vec<u8> = Vec::with_capacity(bs.len() + 16);
r.feed(bs, &mut o);
r.finish_into(&mut o);
rt::vec_::into_str_lossy(o)
}

#[test]
fn deferred_w_probe_email_autolinks_and_malformed_utf_8_md_scalar_parity() {
rt::testing::check(|| {
assert_eq!(&*github("[x](y) powwow@b.com"), "<p><a href=\"y\">x</a> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></p>\n");
assert_eq!(&*github("`x` aww@b.co"), "<p><code>x</code> <a href=\"mailto:aww@b.co\">aww@b.co</a></p>\n");
assert_eq!(&*github("[x](y) a.www.b@c.com"), "<p><a href=\"y\">x</a> <a href=\"mailto:a.www.b@c.com\">a.www.b@c.com</a></p>\n");
assert_eq!(&*github("[x] andrew@b.c"), "<p>[x] <a href=\"mailto:andrew@b.c\">andrew@b.c</a></p>\n");
assert_eq!(&*github("[x](y) aaaaaaaaw@b.com"), "<p><a href=\"y\">x</a> <a href=\"mailto:aaaaaaaaw@b.com\">aaaaaaaaw@b.com</a></p>\n");
assert_eq!(&*github("![i](y) powwow@b.com"), "<p><img src=\"y\" alt=\"i\" /> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></p>\n");
assert_eq!(&*github("| h |\n|---|\n| `a` powwow@b.com |\n"), "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td><code>a</code> <a href=\"mailto:powwow@b.com\">powwow@b.com</a></td>\n</tr>\n</tbody>\n</table>\n");
// Malformed UTF-8 bytes stop before non-continuation bytes in md_scalar.
let f1: [u8; 5] = [95, 97, 95, 0xc2, 0x20];
assert_eq!(&*feed_gfm_bytes(&f1), "<p>_a_\u{fffd}</p>\n");
let f2: [u8; 13] = [91, 0xe2, 93, 58, 32, 117, 114, 108, 10, 10, 91, 0xe2, 93];
assert_eq!(&*feed_gfm_bytes(&f2), "<p><a href=\"url\">\u{fffd}</a></p>\n");
let f3: [u8; 14] = [91, 0xe2, 93, 58, 32, 117, 114, 108, 10, 10, 91, 0xe2, 93, 0x20];
assert_eq!(&*feed_gfm_bytes(&f3), "<p><a href=\"url\">\u{fffd}</a></p>\n");
let f4: [u8; 14] = [91, 0xc2, 0xa1, 93, 58, 32, 47, 117, 10, 10, 91, 0xc2, 97, 93];
assert_eq!(&*feed_gfm_bytes(&f4), "<p>[\u{fffd}a]</p>\n");
Ok(())
});
}

#[test]
fn wave_2_html_escaping_code_info_bare_links_autolink_colons_refs_and_deferred_fences() {
rt::testing::check(|| {
// rh_escape_slow / stage_html_entity across all 6 bytes, HTML vs XHTML, prefix/flush/tail boundaries.
let all6: [u8; 6] = [60, 62, 38, 34, 39, 0];
let mut out_h: Vec<u8> = Vec::with_capacity(64);
rh_escape_html(&mut out_h, &all6);
assert_eq!(&*rt::vec_::into_str_lossy(out_h), "&lt;&gt;&amp;&quot;&#39;\u{fffd}");
let mut out_x: Vec<u8> = Vec::with_capacity(64);
rh_escape_xhtml(&mut out_x, &all6);
assert_eq!(&*rt::vec_::into_str_lossy(out_x), "&lt;&gt;&amp;&quot;'\u{fffd}");
for &pfx in [0u64, 1u64, 31u64, 32u64, 33u64, 255u64, 256u64, 257u64].iter() {
let p = rt::text::repeat("a", pfx);
assert_eq!(&*to_html(&rt::text(&[&"\x60\x60\x60\n", &p, &"<'\n\x60\x60\x60"])), &*rt::text(&[&"<pre><code>", &p, &"&lt;&#39;</code></pre>\n"]));
assert_eq!(&*to_html_with(&rt::text(&[&"\x60\x60\x60\n", &p, &"<'\n\x60\x60\x60"]), Options::commonmark()), &*rt::text(&[&"<pre><code>", &p, &"&lt;'\n</code></pre>\n"]));
}
let q100 = rt::text::repeat("\"", 100);
assert_eq!(&*to_html(&rt::text(&[&"\x60\x60\x60\n", &q100, &"\n\x60\x60\x60"])), &*rt::text(&[&"<pre><code>", &rt::text::repeat("&quot;", 100), &"</code></pre>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"\x60\x60\x60\n", &rt::text::repeat("<", 33), &"x\n\x60\x60\x60"])), &*rt::text(&[&"<pre><code>", &rt::text::repeat("&lt;", 33), &"x</code></pre>\n"]));
// html_code short info fast path across 0/1/32/33, spaces, entities, backslash, and quotes.
let i32 = rt::text::repeat("z", 32);
let i33 = rt::text::repeat("z", 33);
assert_eq!(&*to_html("\x60\x60\x60   \nx\n\x60\x60\x60"), "<pre><code>x</code></pre>\n");
assert_eq!(&*to_html(&rt::text(&[&"\x60\x60\x60  ", &i32, &"  \nx\n\x60\x60\x60"])), &*rt::text(&[&"<pre><code class=\"language-", &i32, &"\">x</code></pre>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"\x60\x60\x60", &i33, &"\nx\n\x60\x60\x60"])), &*rt::text(&[&"<pre><code class=\"language-", &i33, &"\">x</code></pre>\n"]));
assert_eq!(&*to_html("\x60\x60\x60a'b\nx\n\x60\x60\x60"), "<pre><code class=\"language-a&#39;b\">x</code></pre>\n");
assert_eq!(&*to_html_with("\x60\x60\x60a'b\nx\n\x60\x60\x60", Options::commonmark()), "<pre><code class=\"language-a'b\">x\n</code></pre>\n");
assert_eq!(&*to_html("\x60\x60\x60a\\+b\nx\n\x60\x60\x60"), "<pre><code class=\"language-a+b\">x</code></pre>\n");
// close_bracket SIMD bare-link fast path + url_safe cache across exact URL lengths
// 13, 31, 32, 33, 64, 128, 191, 192, 193, 200 (13-byte "https://e.co/" prefix).
for &k in [0u64, 18u64, 19u64, 20u64, 51u64, 115u64, 178u64, 179u64, 180u64, 187u64].iter() {
let u = rt::text(&[&"https://e.co/", &rt::text::repeat("a", k)]);
assert_eq!(u.len() as u64, 13 + k);
assert_eq!(&*github(&rt::text(&[&"[x](", &u, &")"])), &*rt::text(&[&"<p><a href=\"", &u, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &u, &")"])), &*rt::text(&[&"<p><a href=\"", &u, &"\">x</a></p>\n"]));
}
assert_eq!(&*github("[x]() [x](<https://e.co>) [x](a(b)c) [x](a\\)b)"), "<p><a href=\"\">x</a> <a href=\"https://e.co\">x</a> <a href=\"a(b)c\">x</a> <a href=\"a)b\">x</a></p>\n");
// Scalar-tail and 32-byte SIMD URL_BAD_* / stop-mask guards inside 41-byte bare links (offsets 5 and 31).
assert_eq!(&*github(&rt::text(&[&"[x](https://e.co/", &rt::text::repeat("a", 20), &"'b)"])), &*rt::text(&[&"<p><a href=\"https://e.co/", &rt::text::repeat("a", 20), &"&#x27;b\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](https://e.co/", &rt::text::repeat("a", 20), &"'b)"])), &*rt::text(&[&"<p><a href=\"https://e.co/", &rt::text::repeat("a", 20), &"&#39;b\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](https://e.co/", &rt::text::repeat("a", 20), &"\"b)"])), &*rt::text(&[&"<p><a href=\"https://e.co/", &rt::text::repeat("a", 20), &"%22b\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](https://e.co/", &rt::text::repeat("a", 20), &"&amp;b)"])), &*rt::text(&[&"<p><a href=\"https://e.co/", &rt::text::repeat("a", 20), &"&amp;b\">x</a></p>\n"]));
for &off in [5u64, 31u64].iter() {
let pre = rt::text::repeat("a", off);
let suf = rt::text::repeat("b", 40 - off);
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &"\"", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"%22", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &"\"", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&quot;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &"'", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&#x27;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &"'", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&#39;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &"<", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"%3C", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &"<", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&lt;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &">", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"%3E", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &">", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&gt;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &"&", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&amp;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &"&", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"&amp;", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &"\\", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"%5C", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &"\\", &suf, &")"])), &*rt::text(&[&"<p><a href=\"", &pre, &"\\", &suf, &"\">x</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &" ", &suf, &")"])), &*rt::text(&[&"<p>[x](", &pre, &" ", &suf, &")</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &" ", &suf, &")"])), &*rt::text(&[&"<p>[x](", &pre, &" ", &suf, &")</p>\n"]));
for &ctl in ["\x01", "\x1f", "\x7f"].iter() {
assert_eq!(&*github(&rt::text(&[&"[x](", &pre, &ctl, &suf, &")"])), &*rt::text(&[&"<p>[x](", &pre, &ctl, &suf, &")</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &pre, &ctl, &suf, &")"])), &*rt::text(&[&"<p>[x](", &pre, &ctl, &suf, &")</p>\n"]));
}
}
// Same 32-byte SIMD block containing both a URL_BAD byte and closing ')' (exercises bad_u & mask_below(tz)).
let tail40 = rt::text::repeat("z", 40);
assert_eq!(&*github(&rt::text(&[&"[x](a\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a%22b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](a\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a&quot;b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](a'b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a&#x27;b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](a'b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a&#39;b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](a<b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a%3Cb\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](a<b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a&lt;b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](a>b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a%3Eb\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](a>b) ", &tail40])), &*rt::text(&[&"<p><a href=\"a&gt;b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*github(&rt::text(&[&"[x](\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"%22b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"&quot;b\">x</a> ", &tail40, &"</p>\n"]));
let p29 = rt::text::repeat("a", 29);
assert_eq!(&*github(&rt::text(&[&"[x](", &p29, &"\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"", &p29, &"%22b\">x</a> ", &tail40, &"</p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"[x](", &p29, &"\"b) ", &tail40])), &*rt::text(&[&"<p><a href=\"", &p29, &"&quot;b\">x</a> ", &tail40, &"</p>\n"]));
// auto_probe ':' filter & lane 15/31 boundaries plus mailto/xmpp (with ww) and table cell guards.
assert!(github(": no-url") == "<p>: no-url</p>\n" && github("http://e.co") == "<p><a href=\"http://e.co\">http://e.co</a></p>\n");
assert_eq!(auto_probe_min_start(b"w", 0, 0), 0);
assert_eq!(auto_probe_min_start(b":w", 0, 1), 0);
assert_eq!(auto_probe_min_start(b"mailto:ww@b.co", 3, 7), 3);
assert_eq!(auto_probe_min_start(b"xx mailto:ww@b.co", 1, 10), 3);
assert_eq!(auto_probe_min_start(b"mailto:ww@b.co", 0, 14), 14);
assert_eq!(&*github("`a` mailto:ww@b.co"), "<p><code>a</code> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n");
assert_eq!(&*to_html_with("`a` mailto:ww@b.co", Options::gfm()), "<p><code>a</code> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n");
assert_eq!(&*github("`a` xmpp:ww@b.co/r"), "<p><code>a</code> <a href=\"xmpp:ww@b.co/r\">xmpp:ww@b.co/r</a></p>\n");
assert_eq!(&*to_html_with("`a` xmpp:ww@b.co/r", Options::gfm()), "<p><code>a</code> xmpp:ww@b.co/r</p>\n");
assert_eq!(&*github("[x] mailto:www.a@b.co"), "<p>[x] <a href=\"mailto:www.a@b.co\">mailto:www.a@b.co</a></p>\n");
assert_eq!(&*github("[x](u) mailto:a_ww@b.co"), "<p><a href=\"u\">x</a> <a href=\"mailto:a_ww@b.co\">mailto:a_ww@b.co</a></p>\n");
assert_eq!(&*github("![x](u) mailto:ww@b.co"), "<p><img src=\"u\" alt=\"x\" /> <a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n");
assert_eq!(&*github("`a` MAILTO:ww@b.co"), "<p><code>a</code> MAILTO:<a href=\"mailto:ww@b.co\">ww@b.co</a></p>\n");
assert_eq!(&*github("`mailto:`ww@b.co"), "<p><code>mailto:</code><a href=\"mailto:ww@b.co\">ww@b.co</a></p>\n");
for &pad in [0u64, 3u64, 4u64, 5u64, 6u64, 7u64, 19u64, 20u64, 21u64, 22u64, 23u64].iter() {
// "`a` " is 4B: pad 5/21 puts mailto's ':' at cell lane 15/31 (3/19 at row lane 15/31);
// pad 7/23 puts xmpp's ':' at cell lane 15/31 (5/21 at row lane 15/31).
let sp = if pad == 0 {
Str::new()
} else {
rt::text(&[&rt::text::repeat("x", pad - 1), &" "])
};
let para_m = rt::text(&[&"`a` ", &sp, &"mailto:ww@b.co"]);
let para_x = rt::text(&[&"`a` ", &sp, &"xmpp:ww@b.co/r"]);
assert_eq!(&*github(&para_m), &*rt::text(&[&"<p><code>a</code> ", &sp, &"<a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></p>\n"]));
assert_eq!(&*to_html_with(&para_x, Options::gfm()), &*rt::text(&[&"<p><code>a</code> ", &sp, &"xmpp:ww@b.co/r</p>\n"]));
let tbl_m = rt::text(&[&"| h |\n|---|\n| ok |\n| `a` ", &sp, &"mailto:ww@b.co |\n"]);
let tbl_x = rt::text(&[&"| h |\n|---|\n| ok |\n| `a` ", &sp, &"xmpp:ww@b.co/r |\n"]);
let want_m = rt::text(&[&"<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> ", &sp, &"<a href=\"mailto:ww@b.co\">mailto:ww@b.co</a></td>\n</tr>\n</tbody>\n</table>\n"]);
let want_x_g = rt::text(&[&"<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> ", &sp, &"<a href=\"xmpp:ww@b.co/r\">xmpp:ww@b.co/r</a></td>\n</tr>\n</tbody>\n</table>\n"]);
let want_x_s = rt::text(&[&"<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>ok</td>\n</tr>\n<tr>\n<td><code>a</code> ", &sp, &"xmpp:ww@b.co/r</td>\n</tr>\n</tbody>\n</table>\n"]);
assert!(github(&tbl_m) == want_m && to_html_with(&tbl_m, Options::gfm()) == want_m);
assert!(github(&tbl_x) == want_x_g && to_html_with(&tbl_x, Options::gfm()) == want_x_s);
}
for &pad in [1u64, 10u64, 11u64, 12u64, 15u64, 26u64, 27u64, 28u64, 31u64, 32u64].iter() {
let p = rt::text::repeat("a", pad);
assert_eq!(&*github(&rt::text(&[&p, &": no-url"])), &*rt::text(&[&"<p>", &p, &": no-url</p>\n"]));
assert_eq!(&*github(&rt::text(&[&p, &" http://e.co"])), &*rt::text(&[&"<p>", &p, &" <a href=\"http://e.co\">http://e.co</a></p>\n"]));
assert_eq!(&*github(&rt::text(&[&p, &" http:/no"])), &*rt::text(&[&"<p>", &p, &" http:/no</p>\n"]));
assert_eq!(&*github(&rt::text(&[&p, &" www.e.co"])), &*rt::text(&[&"<p>", &p, &" <a href=\"http://www.e.co\">www.e.co</a></p>\n"]));
}
assert_eq!(&*github("see mailto:a@b.co and xmpp:c@d.co"), "<p>see <a href=\"mailto:a@b.co\">mailto:a@b.co</a> and <a href=\"xmpp:c@d.co\">xmpp:c@d.co</a></p>\n");
assert_eq!(&*github("| h |\n|---|\n| a: b |\n| http://e.co |\n"), "<table>\n<thead>\n<tr>\n<th>h</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td>a: b</td>\n</tr>\n<tr>\n<td><a href=\"http://e.co\">http://e.co</a></td>\n</tr>\n</tbody>\n</table>\n");
// ref_is_folded_ascii + finish_para guard (inline link, escaped ], escaped \, isolated uppercase, space, non-ASCII).
assert!(!ref_is_folded_ascii(b"Foo", 0, 3) && ref_is_folded_ascii(b"foo", 0, 3));
assert_eq!(&*github("- [#1](https://e.co/1)\n\n[a\\]b]: https://e.co/2\n[a\\\\]: https://e.co/3\n[FOO  BAR]: https://e.co/4\n[ß]: https://e.co/5\n[FOO]: https://e.co/6\n[bar]: https://e.co/7\n\n[a\\]b] [a\\\\] [foo bar] [ss] [foo] [Bar]\n"), "<ul>\n<li><a href=\"https://e.co/1\">#1</a></li>\n</ul>\n<p><a href=\"https://e.co/2\">a]b</a> <a href=\"https://e.co/3\">a\\</a> <a href=\"https://e.co/4\">foo bar</a> <a href=\"https://e.co/5\">ss</a> <a href=\"https://e.co/6\">foo</a> <a href=\"https://e.co/7\">Bar</a></p>\n");
// parse_line .Deferred transitions: heading, blank lines, fences (``` and ~~~, 3 vs 4 spaces, backtick info).
let def_doc = "[later]\n\n## Title\n\n\x60\x60\x60\n   \x60\x60\n\x60\x60\x60 trail\n    \x60\x60\x60\n   \x60\x60\x60\n\n~~~\nbody\n~~~~\n\n\x60\x60\x60bad \x60tick\x60\n\n[later]: https://e.co/l\n";
assert_eq!(&*github(def_doc), "<p><a href=\"https://e.co/l\">later</a></p>\n<h2>Title</h2>\n<pre><code>   \x60\x60\n\x60\x60\x60 trail\n    \x60\x60\x60\n</code></pre>\n<pre><code>body\n</code></pre>\n<p>\x60\x60\x60bad <code>tick</code></p>\n");
Ok(())
});
}

#[test]
fn gfm_matches_email_autolinks_on_decoded_text_and_urls_after_literal() {
rt::testing::check(|| {
assert_eq!(std::mem::size_of::<Tok>() as u64, 24);
let m = "<a href=\"mailto:a@b.de\">a@b.de</a>";
let mc = "<a href=\"mailto:a@b.c\">a@b.c</a>";
let u = "<a href=\"https://x.y/z\">https://x.y/z</a>";
let cases: &[(Str, Str)] = &[(Str::lit("a\\_b@c.de"), Str::lit("<a href=\"mailto:a_b@c.de\">a_b@c.de</a>")), (Str::lit("foo\\+@bar.example.com"), Str::lit("<a href=\"mailto:foo+@bar.example.com\">foo+@bar.example.com</a>")), (Str::lit("<foo\\+@bar.example.com>"), Str::lit("&lt;<a href=\"mailto:foo+@bar.example.com\">foo+@bar.example.com</a>&gt;")), (Str::lit("<https://foo.bar/baz bim>"), Str::lit("&lt;<a href=\"https://foo.bar/baz\">https://foo.bar/baz</a> bim&gt;")), (Str::lit("foo <https://x.y"), Str::lit("foo &lt;<a href=\"https://x.y\">https://x.y</a>")), (Str::lit("a\\.b@c.de"), Str::lit("<a href=\"mailto:a.b@c.de\">a.b@c.de</a>")), (Str::lit("a\\-b@c.de"), Str::lit("<a href=\"mailto:a-b@c.de\">a-b@c.de</a>")), (Str::lit("a\\@b.de"), rt::text(&[&m])), (Str::lit("a@b\\.de"), rt::text(&[&m])), (Str::lit("a&#64;b.de"), rt::text(&[&m])), (Str::lit("a@b.de"), rt::text(&[&m])), (Str::lit("foo a@b.de bar"), rt::text(&[&"foo ", &m, &" bar"])), (Str::lit("foo @ bar"), Str::lit("foo @ bar")), (Str::lit("*a@b.de*"), rt::text(&[&"<em>", &m, &"</em>"])), (Str::lit("_a@b.de_"), rt::text(&[&"<em>", &m, &"</em>"])), (Str::lit("_a_@b.de"), Str::lit("<em>a</em>@b.de")), (Str::lit("[a@b.de]"), rt::text(&[&"[", &m, &"]"])), (Str::lit("`x` a@b.de"), rt::text(&[&"<code>x</code> ", &m])), (Str::lit("a@b.de `x`"), rt::text(&[&m, &" <code>x</code>"])), (Str::lit("a@b\\-c.de"), Str::lit("<a href=\"mailto:a@b-c.de\">a@b-c.de</a>")), (Str::lit("mailto:a@b.de"), Str::lit("<a href=\"mailto:a@b.de\">mailto:a@b.de</a>")), (Str::lit("mailto:a\\_b@c.de"), Str::lit("<a href=\"mailto:a_b@c.de\">mailto:a_b@c.de</a>")), (Str::lit("mailto\\:a@b.de"), Str::lit("<a href=\"mailto:a@b.de\">mailto:a@b.de</a>")), (Str::lit("xmpp:a\\_b@c.de/r"), Str::lit("<a href=\"xmpp:a_b@c.de/r\">xmpp:a_b@c.de/r</a>")), (Str::lit("a&#95;b@c.de"), Str::lit("<a href=\"mailto:a_b@c.de\">a_b@c.de</a>")), (Str::lit("a\\\\_b@c.de"), Str::lit("a\\<a href=\"mailto:_b@c.de\">_b@c.de</a>")), (Str::lit("a@b.c_"), Str::lit("a@b.c_")), (Str::lit("a@b.de\\_"), Str::lit("a@b.de_")), (Str::lit("[a\\_b@c.de](https://u.test)"), Str::lit("<a href=\"https://u.test\">a_b@c.de</a>")), (Str::lit("![a\\_b@c.de](https://u.test)"), Str::lit("<img src=\"https://u.test\" alt=\"a_b@c.de\" />")), (Str::lit("a@b.de\\.fg"), Str::lit("<a href=\"mailto:a@b.de.fg\">a@b.de.fg</a>")), (Str::lit("_x__.a@b.de!__y_"), Str::lit("<em>x</em><a href=\"mailto:_.a@b.de\">_.a@b.de</a>!_<em>y</em>")), (Str::lit("[![a\\_b@c.de](https://i.test)](https://u.test)"), Str::lit("<a href=\"https://u.test\"><img src=\"https://i.test\" alt=\"a_b@c.de\" /></a>")), (Str::lit("`x` a&#46;b@c.de"), Str::lit("<code>x</code> <a href=\"mailto:a.b@c.de\">a.b@c.de</a>")), (Str::lit("`a`b@c.de"), Str::lit("<code>a</code><a href=\"mailto:b@c.de\">b@c.de</a>")), (Str::lit("<http://foo.bar/baz bim>"), Str::lit("&lt;<a href=\"http://foo.bar/baz\">http://foo.bar/baz</a> bim&gt;")), (Str::lit("<ftp://foo.bar/baz bim>"), Str::lit("&lt;<a href=\"ftp://foo.bar/baz\">ftp://foo.bar/baz</a> bim&gt;")), (Str::lit("\\<https://x.y"), Str::lit("&lt;<a href=\"https://x.y\">https://x.y</a>")), (Str::lit("<www.example.com foo>"), Str::lit("&lt;www.example.com foo&gt;")), (Str::lit("<https://foo.bar/baz>"), Str::lit("<a href=\"https://foo.bar/baz\">https://foo.bar/baz</a>")), (Str::lit("[<https://x.y z>](u)"), Str::lit("<a href=\"u\">&lt;https://x.y z&gt;</a>")), (Str::lit("a@b.c._https://x.y/z_"), rt::text(&[&mc, &".<em>", &u, &"</em>"])), (Str::lit("a@b._https://x.y/z_"), rt::text(&[&"a@b.<em>", &u, &"</em>"])), (Str::lit("a@_www.x.y/z_"), Str::lit("a@<em><a href=\"http://www.x.y/z\">www.x.y/z</a></em>"))];
for (src, want) in cases.iter() {
assert_eq!(&*github(src), &*rt::text(&[&"<p>", &want, &"</p>\n"]));
}
assert_eq!(&*to_html_with("a@b.c._https://x.y/z_", Options::gfm()), &*rt::text(&[&"<p>", &mc, &".<em>", &u, &"</em></p>\n"]));
let tbl_want = rt::str_concat(&rt::text(&[&"<h1>", &m, &"</h1>\n<table>\n<thead>\n<tr>\n<th>", &m, &"</th>\n</tr>\n</thead>\n"]), "<tbody>\n<tr>\n<td>foo @ bar</td>\n</tr>\n</tbody>\n</table>\n");
assert_eq!(&*to_html_with("# a@b.de\n\n| a@b.de |\n|---|\n| foo @ bar |\n", Options::gfm()), &*tbl_want);
assert_eq!(&*to_html_with("xmpp:a\\_b@c.de/r", Options::gfm()), "<p>xmpp:a_b@c.de/r</p>\n");
for &src in ["a\\_b@c.de", "foo\\+@bar.example.com", "<foo\\+@bar.example.com>", "<https://foo.bar/baz bim>", "foo <https://x.y"].iter() {
assert!(!has(&common(src), "<a "));
}
let pool_in = "a@b.de\n\na\\_b@c.de mailto:a\\_b@c.de a@b.c._https://x.y/z_";
let ansi_want = rt::str_concat(&rt::str_concat("\x1b[4ma@b.de\x1b[24m\n\n\x1b[4ma_b@c.de\x1b[24m ", "\x1b[4mmailto:a_b@c.de\x1b[24m "), "\x1b[4ma@b.c\x1b[24m.\x1b[3m\x1b[4mhttps://x.y/z\x1b[24m\x1b[23m\n");
assert_eq!(&*render_text(pool_in, Renderer::ansi(80, Flavor::Gfm)), &*ansi_want);
let mut ev_out = Bytes::new();
parse_events(pool_in, Flavor::Gfm, |batch, inlines| {
for &ev in batch.events.iter() {
if let Block::Para { text, .. } = ev {
record_inlines(text.slice(batch.text), inlines, &mut ev_out);
}
}
});
let ev_want = rt::str_concat("[A(e,1):\"a@b.de\"][A(e,1):\"a_b@c.de\",T:\" \",A(a,1):\"mailto:a_b@c.de\",", "T:\" \",A(e,1):\"a@b.c\",T:\".\",<em>,A(u,1):\"https://x.y/z\",</em>]");
assert_eq!(&*rt::text::from_utf8_lossy(&ev_out), &*ev_want);
Ok(())
});
}
