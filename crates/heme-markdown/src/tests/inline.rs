//! `pkg/md/inline_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_block::*;
#[allow(unused_imports)]
use crate::tests_gfm::*;
#[allow(unused_imports)]
use crate::tests_md::*;
#[allow(unused_imports)]
use crate::tests_raw::*;
#[allow(unused_imports)]
use crate::tests_reference::*;
#[allow(unused_imports)]
use crate::tests_render_ansi::*;

#[test]
fn backslash_escapes_punctuation_but_preserves_letters_utf_8_and_trailing_slash() {
rt::testing::check(|| {
assert_eq!(&*to_html("\\!\\\"\\#\\$\\%\\&\\'\\(\\)\\*\\+\\,\\-\\.\\/"), "<p>!&quot;#$%&amp;&#39;()*+,-./</p>\n");
assert_eq!(&*to_html("\\[\\]\\\\\\^\\_\\`\\{\\|\\}\\~"), "<p>[]\\^_`{|}~</p>\n");
assert_eq!(&*to_html("\\a \\1 \\日"), "<p>\\a \\1 \\日</p>\n");
assert_eq!(&*to_html("trail\\"), "<p>trail\\</p>\n");
assert_eq!(&*to_html("\\\\*em*"), "<p>\\<em>em</em></p>\n");
assert_eq!(&*to_html("a\\\\\nb"), "<p>a\\\nb</p>\n");
assert_eq!(&*to_html("*a*  \nb"), "<p><em>a</em><br>\nb</p>\n");
assert_eq!(&*to_html("a \nb"), "<p>a\nb</p>\n");
Ok(())
});
}

#[test]
fn code_spans_follow_commonmark_matching_space_stripping_and_escaping() {
rt::testing::check(|| {
assert_eq!(&*to_html("` `"), "<p><code> </code></p>\n");
assert_eq!(&*to_html("`  `"), "<p><code>  </code></p>\n");
// Continuation indentation is removed before inline parsing.
assert_eq!(&*to_html("` \n `"), "<p><code>  </code></p>\n");
assert_eq!(&*to_html("`\na\n`"), "<p><code>a</code></p>\n");
assert_eq!(&*to_html("`foo\\`"), "<p><code>foo\\</code></p>\n");
assert_eq!(&*to_html("```a `` b```"), "<p><code>a `` b</code></p>\n");
assert_eq!(&*to_html("`unmatched"), "<p>`unmatched</p>\n");
assert_eq!(&*to_html("``one`"), "<p>``one`</p>\n");
assert_eq!(&*to_html("`*not em* [not](link)`"), "<p><code>*not em* [not](link)</code></p>\n");
// Raw HTML inside a code span is still escaped even with unsafe_html.
let raw: Options = Options { unsafe_html: true, heading_ids: true, flavor: Flavor::Document };
assert_eq!(&*to_html_with("`<b>x</b>`", raw), "<p><code>&lt;b&gt;x&lt;/b&gt;</code></p>\n");
Ok(())
});
}

#[test]
fn emphasis_strong_and_strikethrough_flanking_nesting_and_utf_8_rules() {
rt::testing::check(|| {
assert_eq!(&*to_html("a*b*c"), "<p>a<em>b</em>c</p>\n");
assert_eq!(&*to_html("a**b**c"), "<p>a<strong>b</strong>c</p>\n");
assert_eq!(&*to_html("a_b_c a__b__c"), "<p>a_b_c a__b__c</p>\n");
assert_eq!(&*to_html("(_ok_) *(ok)*"), "<p>(<em>ok</em>) <em>(ok)</em></p>\n");
assert_eq!(&*to_html("a * b * c"), "<p>a * b * c</p>\n");
assert_eq!(&*to_html("___both___"), "<p><em><strong>both</strong></em></p>\n");
assert_eq!(&*to_html("*a **b** c*"), "<p><em>a <strong>b</strong> c</em></p>\n");
assert_eq!(&*to_html("**a *b* c**"), "<p><strong>a <em>b</em> c</strong></p>\n");
assert_eq!(&*to_html("~~*a* **b**~~"), "<p><del><em>a</em> <strong>b</strong></del></p>\n");
// Crossing delimiters never produce misnested HTML tags.
assert_eq!(&*to_html("*a _b* c_"), "<p><em>a _b</em> c_</p>\n");
// Empty delimiter runs stay literal.
assert_eq!(&*to_html("** __ ~~ ~~~~"), "<p>** __ ~~ ~~~~</p>\n");
// Multi-byte UTF-8 and CJK flanking.
assert_eq!(&*to_html("*日本語*"), "<p><em>日本語</em></p>\n");
assert_eq!(&*to_html("日本語*強調*日本語"), "<p>日本語<em>強調</em>日本語</p>\n");
assert_eq!(&*to_html("日本語_通常_日本語"), "<p>日本語_通常_日本語</p>\n");
assert_eq!(&*to_html("**🚀 launch**"), "<p><strong>🚀 launch</strong></p>\n");
Ok(())
});
}

#[test]
fn links_and_images_handle_code_spans_in_labels_escapes_titles_and_nested_links() {
rt::testing::check(|| {
// Code span containing ] or ( inside link label.
assert_eq!(&*to_html("[click `]` here](https://e.test)"), "<p><a href=\"https://e.test\">click <code>]</code> here</a></p>\n");
assert_eq!(&*to_html("[call `(` fn](/doc)"), "<p><a href=\"/doc\">call <code>(</code> fn</a></p>\n");
assert_eq!(&*to_html("`[` not](https://e.test)"), "<p><code>[</code> not](https://e.test)</p>\n");
// Backslash escapes in destination, title and image alt.
assert_eq!(&*to_html("[x](https://e.test/a\\)b \"say \\\"hi\\\"\")"), "<p><a href=\"https://e.test/a)b\" title=\"say &quot;hi&quot;\">x</a></p>\n");
assert_eq!(&*to_html("[x](/u 'single')"), "<p><a href=\"/u\" title=\"single\">x</a></p>\n");
assert_eq!(&*to_html("[x](/u (paren))"), "<p><a href=\"/u\" title=\"paren\">x</a></p>\n");
assert_eq!(&*to_html("![a \\*b\\*](/i.png \"t\")"), "<p><img src=\"/i.png\" alt=\"a *b*\" title=\"t\"></p>\n");
// Nested balanced parens inside bare destination.
assert_eq!(&*to_html("[w](/a(b(c))d)"), "<p><a href=\"/a(b(c))d\">w</a></p>\n");
// Empty label and empty destination.
assert_eq!(&*to_html("[](https://e.test)"), "<p><a href=\"https://e.test\"></a></p>\n");
assert_eq!(&*to_html("[empty]()"), "<p><a href=\"\">empty</a></p>\n");
// Newline separates bare destination from title, or rejects bare destination with junk.
assert_eq!(&*to_html("[x](https://e.test\n\"t\")"), "<p><a href=\"https://e.test\" title=\"t\">x</a></p>\n");
assert_eq!(&*to_html("[x](a\nb)"), "<p>[x](a\nb)</p>\n");
assert_eq!(&*to_html("[x](<unclosed)"), "<p>[x](&lt;unclosed)</p>\n");
// CommonMark §6.3: a link may not contain a link, so the innermost one wins and the outer
// brackets and destination stay literal text.
let nested: Str = to_html("[outer [inner](/b)](/a)");
assert_eq!(count(&nested, "<a "), 1);
assert_eq!(count(&nested, "</a>"), 1);
assert_eq!(&*nested, "<p>[outer <a href=\"/b\">inner</a>](/a)</p>\n");
assert_eq!(&*to_html("[a [b [c](/c)](/b)](/a)"), "<p>[a [b <a href=\"/c\">c</a>](/b)](/a)</p>\n");
// An image is not a link, so a link may surround one whose alt mentions a link.
assert_eq!(&*to_html("[a ![i [b](/b)](/i.png) c](/a)"), "<p><a href=\"/a\">a <img src=\"/i.png\" alt=\"i b\"> c</a></p>\n");
// Deeply nested links retain the innermost link without overflowing.
let deep: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", 100), "x"), &rt::text::repeat("](/u)", 100));
let hd: Str = to_html(&deep);
assert!(has(&hd, "x"));
assert_eq!(count(&hd, "<a "), 1);
Ok(())
});
}

#[test]
fn a17_p1_7_100_kb_of_8000_nested_links_selects_the_innermost_link_without_stack_overflow_or_quadratic_label_re_scanning() {
rt::testing::check(|| {
// 104,001-byte adversarial payload: 8,000 nested `[...](https://a)` links around `x`.
let doc: Str = rt::str_concat(&rt::str_concat(&rt::text::repeat("[", 8000), "x"), &rt::text::repeat("](https://a)", 8000));
assert_eq!(doc.len() as u64, 104001);
// Finishes under 8M steps.
let h: Str = html_within_25m(&doc);
assert_eq!(count(&h, "<a "), 1);
assert_eq!(count(&h, "</a>"), 1);
let want_prefix: Str = rt::text(&[&"<p>", &rt::text::repeat("[", 7999), &"<a href=\"https://a\">x</a>"]);
let want_suffix: Str = rt::text(&[&rt::text::repeat("](https://a)", 7999), &"</p>\n"]);
assert_eq!(&*h, &*rt::text(&[&want_prefix, &want_suffix]));
// Multiple sibling inner links and emphasis/entity-wrapped inner links parse each label once.
assert_eq!(&*to_html("[p [a](https://a) mid [b](https://b) q](https://outer)"), "<p>[p <a href=\"https://a\">a</a> mid <a href=\"https://b\">b</a> q](https://outer)</p>\n");
assert_eq!(&*to_html("[&amp; *[in](https://in \"t&amp;1\")*](https://out \"t&amp;2\")"), "<p>[&amp; <em><a href=\"https://in\" title=\"t&amp;1\">in</a></em>](https://out &quot;t&amp;2&quot;)</p>\n");
Ok(())
});
}

#[test]
fn autolinks_validate_host_presence_and_reject_whitespace_controls_and_angle_brackets() {
rt::testing::check(|| {
assert_eq!(&*to_html("<http://e.test>"), "<p><a href=\"http://e.test\">http://e.test</a></p>\n");
assert_eq!(&*to_html("<HTTPS://E.TEST/p?a=1&b=2>"), "<p><a href=\"HTTPS://E.TEST/p?a=1&amp;b=2\">HTTPS://E.TEST/p?a=1&amp;b=2</a></p>\n");
assert_eq!(&*to_html("<MAILTO:u@e.test>"), "<p><a href=\"MAILTO:u@e.test\">MAILTO:u@e.test</a></p>\n");
assert!(!has(&to_html("<https://>"), "<a "));
assert!(!has(&to_html("<http://>"), "<a "));
assert!(!has(&to_html("<mailto:>"), "<a "));
assert!(!has(&to_html("<https://e.test extra>"), "<a "));
assert!(!has(&to_html("<https://e.test\nnext>"), "<a "));
assert!(!has(&to_html("<https://e.test\x07bell>"), "<a "));
assert!(!has(&to_html("<https://a<b>"), "<a "));
Ok(())
});
}

#[test]
fn raw_html_comments_and_non_tag_angle_brackets_respect_unsafe_html() {
rt::testing::check(|| {
let raw: Options = Options { unsafe_html: true, heading_ids: true, flavor: Flavor::Document };
assert_eq!(&*to_html("<!-- note -->"), "<p>&lt;!-- note --&gt;</p>\n");
assert_eq!(&*to_html_with("<!-- note -->", raw), "<!-- note -->\n");
assert_eq!(&*to_html_with("<?pi?>", raw), "<?pi?>\n");
assert_eq!(&*to_html_with("1 < 2 and <3>", raw), "<p>1 &lt; 2 and &lt;3&gt;</p>\n");
Ok(())
});
}

#[test]
fn url_allowlist_blocks_embedded_controls_escapes_entities_and_huge_schemes() {
rt::testing::check(|| {
assert!(!safe_url_bytes(b"javascript:alert(1)"));
assert!(!safe_url_bytes(b"java\x00script:alert(1)"));
assert!(!safe_url_bytes(b"java\x0bscript:alert(1)"));
assert!(!safe_url_bytes(b"java\x1fscript:alert(1)"));
assert!(!safe_url_bytes(b"  \t\r\n JAVASCRIPT:1"));
assert!(!safe_url_bytes(b"file:///etc/passwd"));
assert!(!safe_url_bytes(b"blob:https://e.test/id"));
assert!(!safe_url_bytes(b"ftp://e.test/f"));
assert!(!safe_url_bytes(b"data:image/svg+xml,<svg/>"));
assert!(!safe_url_bytes(b":leading-colon"));
// Backslash-escaped colon in destination is unescaped and then rejected by safe_url_bytes.
assert_eq!(&*to_html("[x](javascript\\:alert(1))"), "<p>x</p>\n");
// Character references are decoded before the allowlist runs, so an entity cannot smuggle a
// refused scheme through: `&#58;` becomes `:` and the target renders as text.
assert_eq!(&*to_html("[x](javascript&#58;alert(1))"), "<p>x</p>\n");
// Unbounded unknown scheme stays bounded and rejected.
let huge_scheme: Str = rt::str_concat(&rt::text::repeat("a", 20000), ":payload");
assert!(!safe_url_bytes(huge_scheme.as_bytes()));
// Safe relative URLs with colons after path, query or fragment separators.
assert!(safe_url_bytes(b""));
assert!(safe_url_bytes(b"./a:b"));
assert!(safe_url_bytes(b"../a:b"));
assert!(safe_url_bytes(b"dir/a:b"));
assert!(safe_url_bytes(b"?q=a:b"));
assert!(safe_url_bytes(b"#sec:1"));
assert!(safe_url_bytes(b"//cdn.e.test/x"));
assert!(safe_url_bytes(b"http://e.test"));
assert!(safe_url_bytes(b"https://e.test"));
assert!(safe_url_bytes(b"mailto:a@b.c"));
Ok(())
});
}

#[test]
fn adversarial_emphasis_autolinks_code_spans_and_backslashes_stay_linear() {
rt::testing::check(|| {
// Each non-autolink case finishes under 20M steps; the 15k `<https://` flood finishes under 40M.
assert!(html_within_60m(&rt::text::repeat("*a", 15000)).len() > 30000);
assert!(html_within_60m(&rt::text::repeat("_a", 15000)).len() > 30000);
assert!(html_within_60m(&rt::text::repeat("~~a", 15000)).len() > 45000);
assert!(html_within_60m(&rt::str_concat("a", &rt::text::repeat("~", 30000))).len() > 30000);
assert!(html_within_60m(&rt::text::repeat("![", 15000)).len() > 30000);
assert!(html_within_100m(&rt::str_concat(&rt::text::repeat("<https://", 15000), ">")).len() > 100000);
assert!(html_within_60m(&rt::str_concat(&rt::text::repeat("<div ", 15000), ">")).len() > 75000);
assert!(html_within_60m(&rt::text::repeat("`a ", 15000)).len() > 45000);
assert!(html_within_60m(&rt::str_concat(&rt::text::repeat("[a `", 10000), "`](u)")).len() > 40000);
assert!(html_within_60m(&rt::str_concat(&rt::text::repeat("\\", 20000), "|")).len() > 10000);
Ok(())
});
}

/// Whether `b` is one of the eleven bytes that end a run of plain Markdown text; the reference
/// `inl_special_at_b` is held to.
pub(crate) fn ref_special(b: u8) -> bool {
b == b'\\' || b == 96 || b == 42 || b == b'_' || b == b'~' || b == b'[' || b == b']' || b == b'!' || b == 60 || b == 38 || b == b'\n'
}

/// `n` bytes of `a`, with `b` at `at` when `at < n`.
pub(crate) fn probe_bytes(n: u64, at: u64, b: u8) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(n as usize);
for i in 0..n {
rt::push_byte(&mut out, if i == at {
b
} else {
97
});
}
out
}

/// The inline scanner over every length 0..130 with each of the eleven specials at every offset, and
/// over every one of the 256 byte values: one `simd_swizzle` nibble mask decides a whole block, so
/// a wrong table entry or a dropped tail byte would show up as a hit that is not there.
#[test]
fn inl_special_at_b_finds_the_exact_offset_of_a_special_for_all_lengths_offsets_and_byte_values() {
rt::testing::check(|| {
for n in 0..130u64 {
let plain: Bytes = probe_bytes(n, n, 0);
let pb = &plain[..];
assert_eq!(inl_special_at_b(pb, 0, n), n);
for &b in [92u8, 96, 42, 95, 126, 91, 93, 33, 60, 38, 10].iter() {
for at in 0..n {
let v: Bytes = probe_bytes(n, at, b);
let vb = &v[..];
assert_eq!(inl_special_at_b(vb, 0, n), at);
if at > 0 {
assert_eq!(inl_special_at_b(vb, 0, at), at);
}
}
}
}
for v in 0..256u64 {
let b: u8 = v as u8;
let probe: Bytes = probe_bytes(70, 63, b);
let pv = &probe[..];
assert_eq!(inl_special_at_b(pv, 0, 70), (if ref_special(b) {
63
} else {
70
}));
}
Ok(())
});
}

#[test]
fn rule_of_3_emphasis_nesting_follows_commonmark_6_2_and_stays_linear() {
rt::testing::check(|| {
assert_eq!(&*to_html("*foo**bar**baz* **foo*bar*baz**"), "<p><em>foo<strong>bar</strong>baz</em> <strong>foo<em>bar</em>baz</strong></p>\n");
assert_eq!(&*to_html("*foo**bar*"), "<p><em>foo**bar</em></p>\n");
assert_eq!(&*to_html("**foo*bar**"), "<p><strong>foo*bar</strong></p>\n");
assert_eq!(&*to_html("foo***bar***baz"), "<p>foo<em><strong>bar</strong></em>baz</p>\n");
assert_eq!(&*to_html("foo**bar*baz*"), "<p>foo**bar<em>baz</em></p>\n");
assert_eq!(&*to_html("*foo***bar**baz*"), "<p><em>foo</em><strong>bar</strong>baz*</p>\n");
assert_eq!(&*to_html("a***b**c*"), "<p>a<em><strong>b</strong>c</em></p>\n");
assert_eq!(&*to_html("5*6*78"), "<p>5<em>6</em>78</p>\n");
assert_eq!(&*to_html("foo**bar**baz"), "<p>foo<strong>bar</strong>baz</p>\n");
assert_eq!(&*to_html("(_a__b__c_)"), "<p>(<em>a__b__c</em>)</p>\n");
// 20k-char adversarial Rule-of-3 mismatching stacks (s1 probed <= 12M, s2 probed 8M < steps <= 12M;
// both run under 60M, >= 5x headroom).
let s1: Str = rt::text::repeat("*a**a", 4000);
let s2: Str = rt::text::repeat("**a*a", 4000);
assert!(html_within_60m(&s1).len() > 20000);
assert!(html_within_60m(&s2).len() > 20000);
Ok(())
});
}

#[test]
fn raw_nul_bytes_become_u_fffd_in_html_output_per_commonmark_2_3() {
rt::testing::check(|| {
let p: Str = to_html("a\x00b");
assert_eq!(&*p, "<p>a\u{fffd}b</p>\n");
assert!(!has(&p, "\x00"));
// Verify exact UTF-8 encoding EF BF BD for U+FFFD after "<p>a" (offset 4).
assert!(p.as_bytes()[4] == 0xef && p.as_bytes()[5] == 0xbf && p.as_bytes()[6] == 0xbd);
// Exercise 64-byte SIMD, 16-byte SIMD, and scalar tail paths.
let pad64: Str = rt::text::repeat("x", 70);
let long_h: Str = to_html(&rt::text(&[&pad64, &"\x00", &pad64]));
assert!(!has(&long_h, "\x00") && has(&long_h, "\u{fffd}"));
let pad16: Str = rt::text::repeat("y", 20);
let mid_h: Str = to_html(&rt::text(&[&pad16, &"\x00", &pad16]));
assert!(!has(&mid_h, "\x00") && has(&mid_h, "\u{fffd}"));
// Code span, fenced block (0- and 2-space indent), info string, link/image attributes.
assert_eq!(&*to_html("`a\x00b`"), "<p><code>a\u{fffd}b</code></p>\n");
assert_eq!(&*to_html("```rs\x00\na\x00b\n```"), "<pre><code class=\"language-rs\u{fffd}\">a\u{fffd}b</code></pre>\n");
assert_eq!(&*to_html("  ```\n  a\x00b\n  ```"), "<pre><code>a\u{fffd}b</code></pre>\n");
assert_eq!(&*to_html("[t\x00](/p\x00 \"q\x00\")"), "<p><a href=\"/p\u{fffd}\" title=\"q\u{fffd}\">t\u{fffd}</a></p>\n");
assert_eq!(&*to_html("![a\x00](/i\x00 \"t\x00\")"), "<p><img src=\"/i\u{fffd}\" alt=\"a\u{fffd}\" title=\"t\u{fffd}\"></p>\n");
// Raw HTML even with unsafe_html must never emit raw NUL.
let raw: Options = Options { unsafe_html: true, heading_ids: true, flavor: Flavor::Document };
let rh: Str = to_html_with("<b>a\x00b</b>", raw);
assert!(rh == "<p><b>a\u{fffd}b</b></p>\n" && !has(&rh, "\x00"));
// Dangerous scheme obfuscated with NUL is still refused.
assert_eq!(&*to_html("[x](<java\x00script:alert(1)>)"), "<p>x</p>\n");
Ok(())
});
}

#[test]
fn image_alt_strips_nested_inline_syntax_per_commonmark_6_4() {
rt::testing::check(|| {
assert_eq!(&*to_html("![foo *bar*](/x.png)"), "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n");
assert_eq!(&*to_html("![foo **bar** ~~baz~~](/x.png)"), "<p><img src=\"/x.png\" alt=\"foo bar baz\"></p>\n");
assert_eq!(&*to_html("![foo `bar`](/x.png)"), "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n");
assert_eq!(&*to_html("![` a ` and `b\nc`](/x.png)"), "<p><img src=\"/x.png\" alt=\"a and b c\"></p>\n");
assert_eq!(&*to_html("![foo [bar](/u)](/x.png)"), "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n");
assert_eq!(&*to_html("![foo ![bar](/y.png)](/x.png)"), "<p><img src=\"/x.png\" alt=\"foo bar\"></p>\n");
assert_eq!(&*to_html("![a <b>c</b>](/x.png)"), "<p><img src=\"/x.png\" alt=\"a c\"></p>\n");
assert_eq!(&*to_html("![a \\*b\\* and *c*](/x.png)"), "<p><img src=\"/x.png\" alt=\"a *b* and c\"></p>\n");
assert_eq!(&*to_html("![a * b](/x.png)"), "<p><img src=\"/x.png\" alt=\"a * b\"></p>\n");
assert_eq!(&*to_html("![a \"q\" & *b*](/x.png)"), "<p><img src=\"/x.png\" alt=\"a &quot;q&quot; &amp; b\"></p>\n");
assert_eq!(&*to_html("![foo *bar*](javascript:alert(1))"), "<p>foo bar</p>\n");
Ok(())
});
}

#[test]
fn character_references_decode_per_commonmark_2_5_in_text_attributes_alt_and_info_strings() {
rt::testing::check(|| {
// Named references: case matters, and the semicolon is required.
assert_eq!(&*to_html("AT&amp;T &lt;3 &gt; 2 &quot;q&quot; &apos;a&apos;"), "<p>AT&amp;T &lt;3 &gt; 2 &quot;q&quot; &#39;a&#39;</p>\n");
assert_eq!(&*to_html("&copy; &mdash; &ndash; &hellip; &nbsp;"), "<p>© — – … \u{a0}</p>\n");
assert_eq!(&*to_html("&AElig; &frac34; &Dcaron; &HilbertSpace; &DifferentialD;"), "<p>Æ ¾ Ď ℋ ⅆ</p>\n");
assert_eq!(&*to_html("&AMP; &amp;"), "<p>&amp; &amp;</p>\n");
// Decoded values are re-escaped, so a reference can never open a tag or leave an attribute.
assert_eq!(&*to_html("&lt;script&gt;alert(1)&lt;/script&gt;"), "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n");
assert_eq!(&*to_html("&nvlt;"), "<p>&lt;\u{20d2}</p>\n");
// Numeric references in decimal (1-7 digits) and hex (1-6), either hex case.
assert_eq!(&*to_html("&#35; &#1234; &#992;"), "<p># Ӓ Ϡ</p>\n");
assert_eq!(&*to_html("&#X22; &#XD06; &#xcab;"), "<p>&quot; ആ ಫ</p>\n");
assert_eq!(&*to_html("&#x1F600;"), "<p>😀</p>\n");
// `0`, past U+10FFFF and surrogates become U+FFFD (CommonMark §2.3).
assert_eq!(&*to_html("&#0; &#x0; &#x110000; &#xD800; &#xFFFFFF;"), "<p>\u{fffd} \u{fffd} \u{fffd} \u{fffd} \u{fffd}</p>\n");
assert_eq!(&*to_html("&#x10FFFF;"), "<p>\u{10ffff}</p>\n");
// Unknown names, missing semicolons and too many digits stay literal text.
assert_eq!(&*to_html("&#; &#x; &#98765432; &#12345678; &#x1000000; &#abcdef0; &nope; &amp"), "<p>&amp;#; &amp;#x; &amp;#98765432; &amp;#12345678; &amp;#x1000000; &amp;#abcdef0; &amp;nope; &amp;amp</p>\n");
// A backslash-escaped `&` is literal, never a reference.
assert_eq!(&*to_html("\\&amp;"), "<p>&amp;amp;</p>\n");
// Destinations, titles, fence info and image alt decode; code spans and code blocks do not.
assert_eq!(&*to_html("[x](/a&amp;b \"t&amp;t\")"), "<p><a href=\"/a&amp;b\" title=\"t&amp;t\">x</a></p>\n");
assert_eq!(&*to_html("[x](/u \"&#34;\")"), "<p><a href=\"/u\" title=\"&quot;\">x</a></p>\n");
assert_eq!(&*to_html("![a&amp;b](/i?a=1&amp;b=2)"), "<p><img src=\"/i?a=1&amp;b=2\" alt=\"a&amp;b\"></p>\n");
assert_eq!(&*to_html("\x60\x60\x60c&amp;\nx\n\x60\x60\x60"), "<pre><code class=\"language-c&amp;\">x</code></pre>\n");
assert_eq!(&*to_html("\x60a&amp;b\x60"), "<p><code>a&amp;amp;b</code></p>\n");
assert_eq!(&*to_html("\x60\x60\x60\na&amp;b\n\x60\x60\x60"), "<pre><code>a&amp;amp;b</code></pre>\n");
// References cannot smuggle a refused scheme past the allowlist.
assert_eq!(&*to_html("[x](java&#115;cript:alert(1))"), "<p>x</p>\n");
assert_eq!(&*to_html("[x](javascript&colon;alert(1))"), "<p>x</p>\n");
// A wall of 200k bare ampersands finishes under 150M steps.
let amps: Str = rt::text::repeat("&", 200000);
assert!(html_within_300m(&amps).len() > 200000);
Ok(())
});
}

pub(crate) fn auto_link_html(href: &str, label: &str) -> Str {
rt::text(&[&"<p><a href=\"", &href, &"\">", &label, &"</a></p>\n"])
}

#[test]
fn angle_uri_autolinks_decode_character_references_without_backslash_unescaping() {
rt::testing::check(|| {
let base = "https://example.com";
let q_amp = rt::text(&[&base, &"/?a=1&amp;b=2"]);
let want_q = auto_link_html(&q_amp, &q_amp);
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/?a=1&amp;b=2>"])), &*want_q);
assert_eq!(&*github(&rt::text(&[&"<", &base, &"/?a=1&amp;b=2>"])), &*want_q);
assert_eq!(&*to_html(&rt::text(&[&"<", &base, &"/?a=1&amp;b=2>"])), &*want_q);
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/?a=1&b=2>"])), &*want_q);
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/?a=1&#38;b=2>"])), &*want_q);
// Decoded bytes are percent-encoded in CommonMark/GFM hrefs, not in Document mode.
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&#x20;>"])), &*auto_link_html(&rt::text(&[&base, &"/%20"]), &rt::text(&[&base, &"/ "])));
assert_eq!(&*github(&rt::text(&[&"<", &base, &"/&#x20;>"])), &*auto_link_html(&rt::text(&[&base, &"/%20"]), &rt::text(&[&base, &"/ "])));
assert_eq!(&*to_html(&rt::text(&[&"<", &base, &"/&#x20;>"])), &*auto_link_html(&rt::text(&[&base, &"/ "]), &rt::text(&[&base, &"/ "])));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&copy;>"])), &*auto_link_html(&rt::text(&[&base, &"/%C2%A9"]), &rt::text(&[&base, &"/©"])));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&lt;>"])), &*auto_link_html(&rt::text(&[&base, &"/%3C"]), &rt::text(&[&base, &"/&lt;"])));
let q_quot = rt::text(&[&base, &"/?q=&quot;"]);
assert_eq!(&*common(&rt::text(&[&"<", &q_quot, &">"])), &*auto_link_html(&rt::text(&[&base, &"/?q=%22"]), &q_quot));
assert_eq!(&*to_html(&rt::text(&[&"<", &q_quot, &">"])), &*auto_link_html(&q_quot, &q_quot));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&#0;>"])), &*auto_link_html(&rt::text(&[&base, &"/%EF%BF%BD"]), &rt::text(&[&base, &"/\u{fffd}"])));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&notanentity;>"])), &*auto_link_html(&rt::text(&[&base, &"/&amp;notanentity;"]), &rt::text(&[&base, &"/&amp;notanentity;"])));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&&amp;>"])), &*auto_link_html(&rt::text(&[&base, &"/&amp;&amp;"]), &rt::text(&[&base, &"/&amp;&amp;"])));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/&>"])), &*auto_link_html(&rt::text(&[&base, &"/&amp;"]), &rt::text(&[&base, &"/&amp;"])));
// Backslashes are literal in angle autolinks and never suppress entity decoding.
assert_eq!(&*common("<http://example.com/\\[\\]>"), &*auto_link_html("http://example.com/%5C%5B%5C%5D", "http://example.com/\\[\\]"));
assert_eq!(&*common(&rt::text(&[&"<", &base, &"/\\&amp;>"])), &*auto_link_html(&rt::text(&[&base, &"/%5C&amp;"]), &rt::text(&[&base, &"/\\&amp;"])));
// Multiple entities (including trailing unknown ones) and multiple autolinks in one paragraph.
let multi = rt::text(&[&base, &"/?a=1&nope;&amp;b=2&#38;c=3&amp;&nope;&"]);
let multi_out = rt::text(&[&base, &"/?a=1&amp;nope;&amp;b=2&amp;c=3&amp;&amp;nope;&amp;"]);
assert_eq!(&*common(&rt::text(&[&"<", &multi, &">"])), &*auto_link_html(&multi_out, &multi_out));
let para = common("a &amp; <https://e.test/?x=1&amp;y=2> &amp; <https://e.test/?p=1&#38;q=2>");
assert_eq!(&*para, &*rt::str_concat(&rt::str_concat("<p>a &amp; <a href=\"https://e.test/?x=1&amp;y=2\">https://e.test/?x=1&amp;y=2", "</a> &amp; <a href=\"https://e.test/?p=1&amp;q=2\">https://e.test/?p=1&amp;q=2"), "</a></p>\n"));
// Semicolon is invalid in an angle email autolink; bare GFM URL/www links keep raw entities.
assert_eq!(&*common("<foo&amp;bar@example.com>"), "<p>&lt;foo&amp;bar@example.com&gt;</p>\n");
let bare_www = "www.example.org/?a=1&amp;amp;b=2";
let bare_url = rt::text(&[&base, &"/?a=1&amp;amp;b=2"]);
assert_eq!(&*github("www.example.org/?a=1&amp;b=2"), &*auto_link_html(&rt::text(&[&"http://", &bare_www]), bare_www));
assert_eq!(&*github(&rt::text(&[&base, &"/?a=1&amp;b=2"])), &*auto_link_html(&bare_url, &bare_url));
// Refused schemes stay refused and still decode in the plain label; entity-obfuscated
// schemes never become autolinks.
assert_eq!(&*to_html_with("<javascript:a&amp;b>", Options::commonmark()), "<p>javascript:a&amp;b</p>\n");
let plain_js = "<p>&lt;javascript:alert(1)&gt;</p>\n";
assert_eq!(&*common("<java&#115;cript:alert(1)>"), AsRef::<str>::as_ref(&plain_js));
assert_eq!(&*common("<javascript&colon;alert(1)>"), AsRef::<str>::as_ref(&plain_js));
assert_eq!(&*to_html("<java&#115;cript:alert(1)>"), AsRef::<str>::as_ref(&plain_js));
assert_eq!(&*to_html("<javascript&colon;alert(1)>"), AsRef::<str>::as_ref(&plain_js));
// Image alt text, ANSI renderer, and Inlines.parse observe decoded angle URI autolinks.
assert_eq!(&*common(&rt::text(&[&"![<", &base, &"/?a=1&amp;b=2>](/x.png)"])), &*rt::text(&[&"<p><img src=\"/x.png\" alt=\"", &q_amp, &"\" /></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"![<", &base, &"/?a=1&amp;b=2>](/x.png)"])), &*rt::text(&[&"<p><img src=\"/x.png\" alt=\"", &q_amp, &"\"></p>\n"]));
assert_eq!(&*common(&rt::text(&[&"![<", &q_quot, &">](/x.png)"])), &*rt::text(&[&"<p><img src=\"/x.png\" alt=\"", &q_quot, &"\" /></p>\n"]));
assert_eq!(&*to_html(&rt::text(&[&"![<", &q_quot, &">](/x.png)"])), &*rt::text(&[&"<p><img src=\"/x.png\" alt=\"", &q_quot, &"\"></p>\n"]));
let ansi_in = rt::text(&[&"<", &base, &"/?a=1&amp;b=2> ", &base, &"/?a=1&amp;b=2"]);
let ansi_got = render_text(&ansi_in, Renderer::ansi(80, Flavor::Gfm));
let a1 = rt::text(&[&"\x1b[4m", &base, &"/?a=1&b=2\x1b[24m"]);
let a2 = rt::text(&[&"\x1b[4m", &base, &"/?a=1&amp;b=2\x1b[24m"]);
assert_eq!(&*ansi_got, &*rt::text(&[&a1, &" ", &a2, &"\n"]));
assert_eq!(&*render_text(&rt::text(&[&"<", &base, &"/&#x1b;[31m>"]), Renderer::ansi(80, Flavor::Gfm)), &*rt::text(&[&"\x1b[4m", &base, &"/\x1b[24m\n"]));
assert_eq!(&*to_ansi(&rt::text(&[&"![<", &base, &"/?a=1&amp;b=2>](/x.png)"]), 80), &*rt::text(&[&"\x1b[2m[image: ", &base, &"/?a=1&b=2]\x1b[22m\n"]));
let mut ev_out = Bytes::new();
let ev_in = rt::text(&[&"<", &base, &"/?a=1&amp;b=2> <javascript:a&amp;b> ", &base, &"/?a=1&amp;b=2"]);
parse_events(&ev_in, Flavor::Gfm, |batch, inlines| {
for &ev in batch.events.iter() {
if let Block::Para { text, .. } = ev {
record_inlines(text.slice(batch.text), inlines, &mut ev_out);
}
}
});
let ev_want = rt::str_concat(&rt::text(&[&"[A(u,1):\"", &base, &"/?a=1&b=2\",T:\" \",A(u,0):\"javascript:a&b\","]), &rt::text(&[&"T:\" \",A(u,1):\"", &base, &"/?a=1&amp;b=2\"]"]));
assert_eq!(&*rt::text::from_utf8_lossy(&ev_out), &*ev_want);
Ok(())
});
}
