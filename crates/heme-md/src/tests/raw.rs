use super::kit::*;

/// raw block starts pick the end condition of each 4.6 type
#[test]
fn raw_block_starts_pick_the_end_condition_of_each_4_6_type() {
    assert!(matches!(
        raw_block_start("<pre>", false),
        Some(RawBlock::EndTag)
    ));
    assert!(matches!(
        raw_block_start("<ScRiPt src=x>", false),
        Some(RawBlock::EndTag)
    ));
    assert!(matches!(
        raw_block_start("<textarea\trows=2>", false),
        Some(RawBlock::EndTag)
    ));
    assert!(matches!(
        raw_block_start("<style", false),
        Some(RawBlock::EndTag)
    ));
    assert!(raw_block_start("<pre/>", false).is_none());
    assert!(common("</pre>\n# raw\n\nend") == "</pre>\n# raw\n<p>end</p>\n");
    assert!(matches!(
        raw_block_start("<!-- note", false),
        Some(RawBlock::Comment)
    ));
    assert!(matches!(
        raw_block_start("<?php echo", false),
        Some(RawBlock::ProcessingInstruction)
    ));
    assert!(matches!(
        raw_block_start("<!DOCTYPE html>", false),
        Some(RawBlock::Declaration)
    ));
    assert!(matches!(
        raw_block_start("<![CDATA[x", false),
        Some(RawBlock::Cdata)
    ));
    assert!(matches!(
        raw_block_start("<DIV CLASS=\"foo\">", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<xmp>", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<style\n type=\"text/css\">", false),
        Some(RawBlock::EndTag)
    ))
}

/// type 6 names need a delimiter and type 7 fills the line
#[test]
fn type_6_names_need_a_delimiter_and_type_7_fills_the_line() {
    assert!(matches!(
        raw_block_start("<div>", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<div", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<div/>", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("</table >", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<divide>", false),
        Some(RawBlock::Blank)
    ));
    assert!(matches!(
        raw_block_start("<div>", true),
        Some(RawBlock::Blank)
    ));
    assert!(raw_block_start("<divide>", true).is_none());
    assert!(matches!(
        raw_block_start("<x a=1 b='2'>", false),
        Some(RawBlock::Blank)
    ));
    assert!(raw_block_start("<x>text", false).is_none());
    assert!(raw_block_start("<x", false).is_none());
    assert!(raw_block_start("<a:b>", false).is_none());
    assert!(raw_block_start("<33>", false).is_none());
    assert!(matches!(
        raw_block_start("<x>\nfoo", false),
        Some(RawBlock::Blank)
    ))
}

/// an html block closes on the first line that meets its end condition
#[test]
fn an_html_block_closes_on_the_first_line_that_meets_its_end_condition() {
    assert!(raw_block_closes(RawBlock::EndTag, "a </ScRiPt> b"));
    assert!(raw_block_closes(RawBlock::EndTag, "</pre>"));
    assert!(!raw_block_closes(RawBlock::EndTag, "</pre"));
    assert!(!raw_block_closes(RawBlock::EndTag, "<pre>"));
    assert!(raw_block_closes(RawBlock::Comment, "x --> y"));
    assert!(raw_block_closes(RawBlock::Comment, "<!---->"));
    assert!(!raw_block_closes(RawBlock::Comment, "--"));
    assert!(raw_block_closes(RawBlock::ProcessingInstruction, "?>"));
    assert!(!raw_block_closes(
        RawBlock::ProcessingInstruction,
        "? no\n?>"
    ));
    assert!(raw_block_closes(RawBlock::Declaration, "<!DOCTYPE html>"));
    assert!(!raw_block_closes(RawBlock::Declaration, "no close"));
    assert!(raw_block_closes(RawBlock::Cdata, "x ]]> y"));
    assert!(!raw_block_closes(RawBlock::Cdata, "]]"));
    assert!(!raw_block_closes(RawBlock::Blank, "anything"));
    assert!(!raw_block_closes(RawBlock::Comment, "no close\n-->"))
}

fn tag_end(s: &str) -> Option<usize> {
    let mut scan = RawScan::new();
    raw_inline_end(s, 0, &mut scan)
}

/// inline raw html tags reach the > that ends them
#[test]
fn inline_raw_html_tags_reach_the_that_ends_them() {
    assert!(matches!(tag_end("<a>"), Some(3)));
    assert!(matches!(tag_end("<a b=\"c\">"), Some(9)));
    assert!(matches!(tag_end("<a b='c' />"), Some(11)));
    assert!(matches!(tag_end("<a b=c>"), Some(7)));
    assert!(matches!(tag_end("<a b = c>"), Some(9)));
    assert!(matches!(tag_end("<a/>"), Some(4)));
    assert!(matches!(tag_end("</a >"), Some(5)));
    assert!(matches!(tag_end("<a\nb=\"c\">"), Some(9)));
    assert!(tag_end("<a b=\"c\"d>").is_none());
    assert!(tag_end("<a b=>").is_none());
    assert!(tag_end("<a:b>").is_none());
    assert!(tag_end("<33>").is_none());
    assert!(tag_end("<__>").is_none());
    assert!(tag_end("<a h*#ref=\"hi\">").is_none());
    assert!(tag_end("<a href=\"hi'>").is_none());
    assert!(tag_end("<https://x>").is_none());
    assert!(tag_end("<a href='bar'title=title>").is_none());
    assert!(tag_end("</a href=\"foo\">").is_none());
    assert!(tag_end("<a href=\"\\\"\">").is_none());
    assert!(matches!(tag_end("<a  /><b2"), Some(6)));
    assert!(matches!(
        tag_end("<a foo=\"bar\" bam = 'baz <em>\"</em>'>"),
        Some(36)
    ))
}

/// inline comments, instructions, declarations and cdata match 6.6
#[test]
fn inline_comments_instructions_declarations_and_cdata_match_6_6() {
    assert!(matches!(tag_end("<!-- hi -->"), Some(11)));
    assert!(matches!(tag_end("<!---->"), Some(7)));
    assert!(matches!(tag_end("<!-->"), Some(5)));
    assert!(matches!(tag_end("<!--->"), Some(6)));
    assert!(tag_end("<!-- x").is_none());
    assert!(matches!(tag_end("<?php ?>"), Some(8)));
    assert!(tag_end("<?>").is_none());
    assert!(matches!(tag_end("<!DOCTYPE html>"), Some(15)));
    assert!(matches!(tag_end("<![CDATA[x]]>"), Some(13)));
    assert!(tag_end("<![CDATA[x").is_none());
    assert!(tag_end("text").is_none())
}

/// a malformed opener costs one pass and the cache keeps later matches
#[test]
fn a_malformed_opener_costs_one_pass_and_the_cache_keeps_later_matches() {
    let mut sc = RawScan::new();
    assert!(raw_inline_end("<!--a<!--b<!--c", 0, &mut sc).is_none());
    assert!(raw_inline_end("<!--a<!--b<!--c", 5, &mut sc).is_none());
    let mut ok = RawScan::new();
    assert!(matches!(
        raw_inline_end("<!--a<!--b-->c", 0, &mut ok),
        Some(13)
    ))
}

/// gfm tagfilter blocks the nine nested-html elements
#[test]
fn gfm_tagfilter_blocks_the_nine_nested_html_elements() {
    assert!(gfm_disallowed_tag("<title>x"));
    assert!(gfm_disallowed_tag("</TITLE >"));
    assert!(gfm_disallowed_tag("<xmp/>"));
    assert!(gfm_disallowed_tag("<script"));
    assert!(gfm_disallowed_tag("<plaintext"));
    assert!(gfm_disallowed_tag("<noembed"));
    assert!(!gfm_disallowed_tag("<stylesheet>"));
    assert!(!gfm_disallowed_tag("<titlebar>"));
    assert!(gfm_disallowed_tag("<script\x0c>alert(1)"));
    assert!(gfm_disallowed_tag("</script\x0c>"));
    assert!(gfm_disallowed_tag("<iframe\x0c>"));
    assert!(gfm_disallowed_tag("<style\x0c>"));
    assert!(gfm_disallowed_tag("<textarea\x0c>"));
    assert!(!gfm_disallowed_tag("<scriptx>"));
    assert!(!gfm_disallowed_tag("<script\x0b>"));
    assert!(!gfm_disallowed_tag("<div>"));
    assert!(!gfm_disallowed_tag("text"));
    assert!(raw_block_start("<script\x0c>", false).is_none())
}

/// type-7 html block start stays on the first line
#[test]
fn type_7_html_block_start_stays_on_the_first_line() {
    assert!(raw_block_start("<x\nfoo>\n# raw\n", false).is_none());
    assert!(raw_block_start("<x\rfoo>", false).is_none());
    assert!(raw_block_start("<x a=\"1\n2\">\n", false).is_none());
    assert!(raw_block_start("</x\n>\n", false).is_none());
    assert!(matches!(
        raw_block_start("<x>  \r\nfoo", false),
        Some(RawBlock::Blank)
    ));
    assert!(raw_block_start("<x>text\n", false).is_none());

    let mut cfg = Options::commonmark();
    cfg.unsafe_html = true;
    assert!(to_html_with("<x\nfoo>\n# raw\n", cfg) == "<p><x\nfoo></p>\n<h1>raw</h1>\n")
}
