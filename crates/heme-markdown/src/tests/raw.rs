//! `pkg/md/raw_tests.blood`.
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
use crate::tests_reference::*;
#[allow(unused_imports)]
use crate::tests_render_ansi::*;

#[test]
fn raw_block_starts_pick_the_end_condition_of_each_4_6_type() {
rt::testing::check(|| {
assert!(matches!(raw_block_start(b"<pre>", false), Some(RawBlock::UntilEndTag)));
assert!(matches!(raw_block_start(b"<ScRiPt src=x>", false), Some(RawBlock::UntilEndTag)));
assert!(matches!(raw_block_start(b"<textarea\trows=2>", false), Some(RawBlock::UntilEndTag)));
assert!(matches!(raw_block_start(b"<style", false), Some(RawBlock::UntilEndTag)));
assert!(matches!(raw_block_start(b"<pre/>", false), None));
assert_eq!(&*common("</pre>\n# raw\n\nend"), "</pre>\n# raw\n<p>end</p>\n");
assert!(matches!(raw_block_start(b"<!-- note", false), Some(RawBlock::UntilComment)));
assert!(matches!(raw_block_start(b"<?php echo", false), Some(RawBlock::UntilPi)));
assert!(matches!(raw_block_start(b"<!DOCTYPE html>", false), Some(RawBlock::UntilGt)));
assert!(matches!(raw_block_start(b"<![CDATA[x", false), Some(RawBlock::UntilCdata)));
assert!(matches!(raw_block_start(b"<DIV CLASS=\"foo\">", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<xmp>", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<style\n type=\"text/css\">", false), Some(RawBlock::UntilEndTag)));
Ok(())
});
}

#[test]
fn type_6_names_need_a_delimiter_and_type_7_fills_the_line() {
rt::testing::check(|| {
assert!(matches!(raw_block_start(b"<div>", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<div", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<div/>", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"</table >", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<divide>", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<div>", true), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<divide>", true), None));
assert!(matches!(raw_block_start(b"<x a=1 b='2'>", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<x>text", false), None));
assert!(matches!(raw_block_start(b"<x", false), None));
assert!(matches!(raw_block_start(b"<a:b>", false), None));
assert!(matches!(raw_block_start(b"<33>", false), None));
assert!(matches!(raw_block_start(b"<x>\nfoo", false), Some(RawBlock::UntilBlank)));
Ok(())
});
}

#[test]
fn an_html_block_closes_on_the_first_line_that_meets_its_end_condition() {
rt::testing::check(|| {
assert!(raw_block_closes(RawBlock::UntilEndTag, b"a </ScRiPt> b"));
assert!(raw_block_closes(RawBlock::UntilEndTag, b"</pre>"));
assert!(!raw_block_closes(RawBlock::UntilEndTag, b"</pre"));
assert!(!raw_block_closes(RawBlock::UntilEndTag, b"<pre>"));
assert!(raw_block_closes(RawBlock::UntilComment, b"x --> y"));
assert!(raw_block_closes(RawBlock::UntilComment, b"<!---->"));
assert!(!raw_block_closes(RawBlock::UntilComment, b"--"));
assert!(raw_block_closes(RawBlock::UntilPi, b"?>"));
assert!(!raw_block_closes(RawBlock::UntilPi, b"? no\n?>"));
assert!(raw_block_closes(RawBlock::UntilGt, b"<!DOCTYPE html>"));
assert!(!raw_block_closes(RawBlock::UntilGt, b"no close"));
assert!(raw_block_closes(RawBlock::UntilCdata, b"x ]]> y"));
assert!(!raw_block_closes(RawBlock::UntilCdata, b"]]"));
assert!(!raw_block_closes(RawBlock::UntilBlank, b"anything"));
assert!(!raw_block_closes(RawBlock::UntilComment, b"no close\n-->"));
Ok(())
});
}

pub(crate) fn tag_end(s: &str) -> Option<u64> {
let mut scan = RawScan { comment: INL_NONE, pi: INL_NONE, cdata: INL_NONE, gt: INL_NONE, dq: INL_NONE, sq: INL_NONE };
raw_inline_end(s.as_bytes(), 0, &mut scan)
}

#[test]
fn inline_raw_html_tags_reach_the_that_ends_them() {
rt::testing::check(|| {
assert!(matches!(tag_end("<a>"), Some(3)));
assert!(matches!(tag_end("<a b=\"c\">"), Some(9)));
assert!(matches!(tag_end("<a b='c' />"), Some(11)));
assert!(matches!(tag_end("<a b=c>"), Some(7)));
assert!(matches!(tag_end("<a b = c>"), Some(9)));
assert!(matches!(tag_end("<a/>"), Some(4)));
assert!(matches!(tag_end("</a >"), Some(5)));
assert!(matches!(tag_end("<a\nb=\"c\">"), Some(9)));
assert!(matches!(tag_end("<a b=\"c\"d>"), None));
assert!(matches!(tag_end("<a b=>"), None));
assert!(matches!(tag_end("<a:b>"), None));
assert!(matches!(tag_end("<33>"), None));
assert!(matches!(tag_end("<__>"), None));
assert!(matches!(tag_end("<a h*#ref=\"hi\">"), None));
assert!(matches!(tag_end("<a href=\"hi'>"), None));
assert!(matches!(tag_end("<https://x>"), None));
assert!(matches!(tag_end("<a href='bar'title=title>"), None));
assert!(matches!(tag_end("</a href=\"foo\">"), None));
assert!(matches!(tag_end("<a href=\"\\\"\">"), None));
assert!(matches!(tag_end("<a  /><b2"), Some(6)));
assert!(matches!(tag_end("<a foo=\"bar\" bam = 'baz <em>\"</em>'>"), Some(36)));
Ok(())
});
}

#[test]
fn inline_comments_instructions_declarations_and_cdata_match_6_6() {
rt::testing::check(|| {
assert!(matches!(tag_end("<!-- hi -->"), Some(11)));
assert!(matches!(tag_end("<!---->"), Some(7)));
assert!(matches!(tag_end("<!-->"), Some(5)));
assert!(matches!(tag_end("<!--->"), Some(6)));
assert!(matches!(tag_end("<!-- x"), None));
assert!(matches!(tag_end("<?php ?>"), Some(8)));
assert!(matches!(tag_end("<?>"), None));
assert!(matches!(tag_end("<!DOCTYPE html>"), Some(15)));
assert!(matches!(tag_end("<![CDATA[x]]>"), Some(13)));
assert!(matches!(tag_end("<![CDATA[x"), None));
assert!(matches!(tag_end("text"), None));
Ok(())
});
}

#[test]
fn a_malformed_opener_costs_one_pass_and_the_cache_keeps_later_matches() {
rt::testing::check(|| {
let mut sc = RawScan { comment: INL_NONE, pi: INL_NONE, cdata: INL_NONE, gt: INL_NONE, dq: INL_NONE, sq: INL_NONE };
assert!(matches!(raw_inline_end(b"<!--a<!--b<!--c", 0, &mut sc), None));
assert!(matches!(raw_inline_end(b"<!--a<!--b<!--c", 5, &mut sc), None));
let mut ok = RawScan { comment: INL_NONE, pi: INL_NONE, cdata: INL_NONE, gt: INL_NONE, dq: INL_NONE, sq: INL_NONE };
assert!(matches!(raw_inline_end(b"<!--a<!--b-->c", 0, &mut ok), Some(13)));
Ok(())
});
}

#[test]
fn gfm_tagfilter_blocks_the_nine_nested_html_elements() {
rt::testing::check(|| {
assert!(gfm_disallowed_tag(b"<title>x"));
assert!(gfm_disallowed_tag(b"</TITLE >"));
assert!(gfm_disallowed_tag(b"<xmp/>"));
assert!(gfm_disallowed_tag(b"<script"));
assert!(gfm_disallowed_tag(b"<plaintext"));
assert!(gfm_disallowed_tag(b"<noembed"));
assert!(!gfm_disallowed_tag(b"<stylesheet>"));
assert!(!gfm_disallowed_tag(b"<titlebar>"));
assert!(gfm_disallowed_tag(b"<script\x0c>alert(1)"));
assert!(gfm_disallowed_tag(b"</script\x0c>"));
assert!(gfm_disallowed_tag(b"<iframe\x0c>"));
assert!(gfm_disallowed_tag(b"<style\x0c>"));
assert!(gfm_disallowed_tag(b"<textarea\x0c>"));
assert!(!gfm_disallowed_tag(b"<scriptx>"));
assert!(!gfm_disallowed_tag(b"<script\x0b>"));
assert!(!gfm_disallowed_tag(b"<div>"));
assert!(!gfm_disallowed_tag(b"text"));
assert!(matches!(raw_block_start(b"<script\x0c>", false), None));
Ok(())
});
}

#[test]
fn type_7_html_block_start_stays_on_the_first_line() {
rt::testing::check(|| {
assert!(matches!(raw_block_start(b"<x\nfoo>\n# raw\n", false), None));
assert!(matches!(raw_block_start(b"<x\rfoo>", false), None));
assert!(matches!(raw_block_start(b"<x a=\"1\n2\">\n", false), None));
assert!(matches!(raw_block_start(b"</x\n>\n", false), None));
assert!(matches!(raw_block_start(b"<x>  \r\nfoo", false), Some(RawBlock::UntilBlank)));
assert!(matches!(raw_block_start(b"<x>text\n", false), None));
let mut cfg = Options::commonmark();
cfg.unsafe_html = true;
assert_eq!(&*to_html_with("<x\nfoo>\n# raw\n", cfg), "<p><x\nfoo></p>\n<h1>raw</h1>\n");
Ok(())
});
}
