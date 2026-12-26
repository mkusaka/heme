//! Tests for `md`: block and inline HTML5/CommonMark/GFM rendering, URL allowlisting and angle
//! autolinks, ANSI styling and wrapping, linear-time adversarial guards, streaming and bookmark
//! replay, `Batch` source-offset mapping, `reset` isolation, empty-list-item blank-line handling,
//! zero-allocation `@budget` guards, and seeded property checks against independent oracles.
use super::kit::*;

// Shared helpers and step-budget wrappers for sibling tests in namespace md

// Each tier sits well below quadratic step counts while leaving at least 2x linear headroom.

// push_quoted escapes every '\n' to "\\n", so a literal "\n!FAULT:" cannot be forged by user text.
const TRACE_FAULT_PREFIX: &str = "\n!FAULT:";

// Types and fixture tables
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EscapeKind {
    Html,
    Xhtml,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LengthTier {
    Short,
    Lane,
    Staged,
    Long,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EntityShape {
    Decimal,
    HexLower,
    HexUpper,
    Named,
    Invalid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum UrlShape {
    AllowedScheme,
    BlockedScheme,
    Relative,
    Obfuscated,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AutolinkShape {
    Uri,
    Email,
    BadUri,
    BadEmail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BlockShape {
    Heading,
    Paragraph,
    Quote,
    BulletList,
    OrderedList,
    Fence,
    Rule,
    Table,
    RefPair,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LineEnding {
    Lf,
    Crlf,
    Cr,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FenceMarker {
    Backtick,
    Tilde,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OpenFrame {
    InlineTag(Tag),
    Link,
    Image,
}

struct AnsiSequenceCase {
    input: &'static str,
    end: usize,
    width: usize,
}

const LENGTH_TIERS: [LengthTier; 4] = [
    LengthTier::Short,
    LengthTier::Lane,
    LengthTier::Staged,
    LengthTier::Long,
];
const ENTITY_SHAPES: [EntityShape; 5] = [
    EntityShape::Decimal,
    EntityShape::HexLower,
    EntityShape::HexUpper,
    EntityShape::Named,
    EntityShape::Invalid,
];
const URL_SHAPES: [UrlShape; 4] = [
    UrlShape::AllowedScheme,
    UrlShape::BlockedScheme,
    UrlShape::Relative,
    UrlShape::Obfuscated,
];
const AUTOLINK_SHAPES: [AutolinkShape; 4] = [
    AutolinkShape::Uri,
    AutolinkShape::Email,
    AutolinkShape::BadUri,
    AutolinkShape::BadEmail,
];
const BLOCK_SHAPES: [BlockShape; 9] = [
    BlockShape::Heading,
    BlockShape::Paragraph,
    BlockShape::Quote,
    BlockShape::BulletList,
    BlockShape::OrderedList,
    BlockShape::Fence,
    BlockShape::Rule,
    BlockShape::Table,
    BlockShape::RefPair,
];
const LINE_ENDINGS: [LineEnding; 3] = [LineEnding::Lf, LineEnding::Crlf, LineEnding::Cr];
const FENCE_MARKERS: [FenceMarker; 2] = [FenceMarker::Backtick, FenceMarker::Tilde];
pub const FLAVORS: [Flavor; 3] = [Flavor::Document, Flavor::CommonMark, Flavor::Gfm];

const HTML_BLOCK_CASES: [(&str, &str); 15] = [
    ("a < b & c", "<p>a &lt; b &amp; c</p>\n"),
    (
        "a \"quoted\" 'x'",
        "<p>a &quot;quoted&quot; &#39;x&#39;</p>\n",
    ),
    (
        "# Hello, World ##",
        "<h1 id=\"hello-world\">Hello, World</h1>\n",
    ),
    ("###### six", "<h6 id=\"six\">six</h6>\n"),
    ("Title\n=====", "<h1 id=\"title\">Title</h1>\n"),
    ("Sub\n---", "<h2 id=\"sub\">Sub</h2>\n"),
    ("---", "<hr>\n"),
    ("* * *", "<hr>\n"),
    ("_ _ _", "<hr>\n"),
    (
        "~~~rust\nfn main() { 1 < 2 }\n~~~",
        "<pre><code class=\"language-rust\">fn main() { 1 &lt; 2 }</code></pre>\n",
    ),
    ("~~~~\n~~~\n~~~~", "<pre><code>~~~</code></pre>\n"),
    ("\x60\x60\x60\na\nb", "<pre><code>a\nb</code></pre>\n"),
    ("> a\n> b", "<blockquote>\n<p>a\nb</p>\n</blockquote>\n"),
    (
        "> > x",
        "<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n</blockquote>\n",
    ),
    ("- a\n- b", "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n"),
];

const HTML_BLOCK_CONTAINS: [(&str, &str); 7] = [
    ("\x60\x60\x60\na\n\x60\x60\x60\nb", "<p>b</p>"),
    ("3. a\n4. b", "<ol start=\"3\">"),
    ("1) a", "<li>a</li>"),
    (
        "- [x] done",
        "<input type=\"checkbox\" disabled checked> done",
    ),
    ("- [ ] todo", "<input type=\"checkbox\" disabled> todo"),
    ("|a|b|\n|:-:|:-:|\n|x|y|", "text-align: center"),
    ("| a |\n|---|\n| x \\| y |", "<td>x | y</td>"),
];

const HTML_INLINE_CASES: [(&str, &str); 18] = [
    (
        "*a* _b_ **c** __d__",
        "<p><em>a</em> <em>b</em> <strong>c</strong> <strong>d</strong></p>\n",
    ),
    ("***a***", "<p><em><strong>a</strong></em></p>\n"),
    ("~~c~~ and ~one~", "<p><del>c</del> and ~one~</p>\n"),
    ("snake_case_name", "<p>snake_case_name</p>\n"),
    ("\x60a  b\x60", "<p><code>a  b</code></p>\n"),
    (
        "\x60\x60 a \x60 b \x60\x60",
        "<p><code>a \x60 b</code></p>\n",
    ),
    ("\x60\x60 a \x60\x60", "<p><code>a</code></p>\n"),
    ("\x60a\nb\x60", "<p><code>a b</code></p>\n"),
    ("<b>hi</b>", "<p>&lt;b&gt;hi&lt;/b&gt;</p>\n"),
    ("a  \nb", "<p>a<br>\nb</p>\n"),
    ("a\\\nb", "<p>a<br>\nb</p>\n"),
    ("a\nb", "<p>a\nb</p>\n"),
    ("\\*a\\* \\_b\\_", "<p>*a* _b_</p>\n"),
    ("x ~~~a~~~", "<p>x ~<del>a</del>~</p>\n"),
    ("x ~~~a~~ b ~~", "<p>x ~<del>a</del> b ~~</p>\n"),
    ("x ~~a~~~b~~", "<p>x <del>a</del>~b~~</p>\n"),
    (
        "x ~~y ~~~a~~ b~~",
        "<p>x <del>y ~<del>a</del> b</del></p>\n",
    ),
    ("x ~~~~a~~~~", "<p>x <del><del>a</del></del></p>\n"),
];

const COMMONMARK_INLINE_CASES: [(&str, &str); 10] = [
    ("x &#32;&#32;\ny", "<p>x   \ny</p>\n"),
    ("a\t  \nb\t\nc", "<p>a<br />\nb\nc</p>\n"),
    ("x ````z \\``code`", "<p>x ````z `<code>code</code></p>\n"),
    (
        "~~~&#32;md&#32;foo\nx\n~~~",
        "<pre><code class=\"language-md\">x\n</code></pre>\n",
    ),
    (
        "<http://a.b/\x00>",
        "<p><a href=\"http://a.b/%EF%BF%BD\">http://a.b/\u{fffd}</a></p>\n",
    ),
    (
        "word ` <&> `\n*then* `a\nb`  \n**done**",
        "<p>word <code>&lt;&amp;&gt;</code>\n<em>then</em> <code>a b</code><br />\n<strong>done</strong></p>\n",
    ),
    (
        "`a`_b_ `c` *d* `x\u{0000}y`",
        "<p><code>a</code><em>b</em> <code>c</code> <em>d</em> <code>x\u{fffd}y</code></p>\n",
    ),
    (
        "*one **two** *three* end*",
        "<p><em>one <strong>two</strong> <em>three</em> end</em></p>\n",
    ),
    ("*one **two** end", "<p>*one <strong>two</strong> end</p>\n"),
    ("*x y_ z_", "<p>*x y_ z_</p>\n"),
];

const HTML_LINK_CASES: [(&str, &str); 32] = [
    (
        "[x](https://e.test \"t&\")",
        "<p><a href=\"https://e.test\" title=\"t&amp;\">x</a></p>\n",
    ),
    ("![a](/i.png)", "<p><img src=\"/i.png\" alt=\"a\"></p>\n"),
    ("[x](<a b>)", "<p><a href=\"a b\">x</a></p>\n"),
    ("[x](/a(b)c)", "<p><a href=\"/a(b)c\">x</a></p>\n"),
    (
        "<https://e.test>",
        "<p><a href=\"https://e.test\">https://e.test</a></p>\n",
    ),
    (
        "<mailto:a@b.c>",
        "<p><a href=\"mailto:a@b.c\">mailto:a@b.c</a></p>\n",
    ),
    (
        "<script>alert(1)</script>",
        "<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n",
    ),
    ("[x](javascript:alert(1))", "<p>x</p>\n"),
    ("[x](JaVaScRiPt:alert(1))", "<p>x</p>\n"),
    ("[x](<java\tscript:alert(1)>)", "<p>x</p>\n"),
    ("[x](<\t javascript:alert(1)>)", "<p>x</p>\n"),
    ("![x](data:text/html,hi)", "<p>x</p>\n"),
    ("[x](vbscript:msgbox)", "<p>x</p>\n"),
    ("[x](httpx:foo)", "<p>x</p>\n"),
    ("[x](ms-msdt:foo)", "<p>x</p>\n"),
    ("[x](view-source:https://e.test)", "<p>x</p>\n"),
    ("[x](web+evil:payload)", "<p>x</p>\n"),
    ("[x](a.b+c-d:foo)", "<p>x</p>\n"),
    ("[x](<\x7fjavascript:alert(1)>)", "<p>x</p>\n"),
    ("[x](<java\x7fscript:alert(1)>)", "<p>x</p>\n"),
    ("![x](<\x7fdata:text/html,1>)", "<p>x</p>\n"),
    (
        "[x](java\tscript:alert(1))",
        "<p>[x](java\tscript:alert(1))</p>\n",
    ),
    ("[x](a b)", "<p>[x](a b)</p>\n"),
    (
        "[![alt](img.png)](https://e.test)",
        "<p><a href=\"https://e.test\"><img src=\"img.png\" alt=\"alt\"></a></p>\n",
    ),
    ("[a [b] c](/u)", "<p><a href=\"/u\">a [b] c</a></p>\n"),
    (
        "[![a](i)](/u)",
        "<p><a href=\"/u\"><img src=\"i\" alt=\"a\"></a></p>\n",
    ),
    (
        "[bad](a b) [ok](  https://e.test  \"hi\"  ) [ang](  <a b>  't'  ) [empty]()",
        "<p>[bad](a b) <a href=\"https://e.test\" title=\"hi\">ok</a> <a href=\"a b\" title=\"t\">ang</a> <a href=\"\">empty</a></p>\n",
    ),
    (
        "[x](https://e.test (a\\(b\\)c))",
        "<p><a href=\"https://e.test\" title=\"a(b)c\">x</a></p>\n",
    ),
    (
        "[x](https://e.test \"a\\\\\")",
        "<p><a href=\"https://e.test\" title=\"a\\\">x</a></p>\n",
    ),
    ("[x](<a\\>b>)", "<p><a href=\"a&gt;b\">x</a></p>\n"),
    ("[x](<a\\<b>)", "<p><a href=\"a&lt;b\">x</a></p>\n"),
    (
        "[x](<https://e.test/a)b>)",
        "<p><a href=\"https://e.test/a)b\">x</a></p>\n",
    ),
];

const HTML_LINK_CONTAINS: [(&str, &str); 6] = [
    ("[x](https://e.test/?a=1&b=2)", "a=1&amp;b=2"),
    ("[x](../a/b.md#c)", "href=\"../a/b.md#c\""),
    ("[x](#top)", "href=\"#top\""),
    ("[x](//e.test/a)", "href=\"//e.test/a\""),
    ("[x](a.b/c)", "href=\"a.b/c\""),
    ("[x](a-b_c?q)", "href=\"a-b_c?q\""),
];

const HTML_LINK_ABSENT: [(&str, &str); 8] = [
    ("[x](<\n javascript:alert(1)>)", "<a "),
    ("[x](https://e.test \"abc\\\")", "<a "),
    ("[x](https://e.test \"a\" \"b\")", "<a "),
    ("[x](https://e.test 'a' 'b')", "<a "),
    ("[x](https://e.test (a(b)c))", "<a "),
    ("[x](<a<b>)", "<a "),
    ("[x](<a\nb>)", "<a "),
    ("[x](<https://e.test>\"t\")", "title="),
];

const ANGLE_AUTOLINK_VALID: [&str; 8] = [
    "https://example.com/a$b$",
    "HTTP://EXAMPLE.COM",
    "mailto:a@b.c",
    "ab:c",
    "user@example.com",
    "user$x$@localhost",
    "a$x$@b",
    "first.last+tag$1@sub-1.example.org",
];

const ANGLE_AUTOLINK_INVALID: [&str; 17] = [
    "",
    "a:b",
    "1a:b",
    "http://a b",
    "https://a>b",
    "https://a<b",
    "a>b@c.d",
    "a@b>c.d",
    "x@y.z](dest)",
    "a b@c.d",
    "a@b..c",
    "a@-b.c",
    "a@b-.c",
    "@localhost",
    "user@",
    "a@b@c",
    "\"quoted\"@example.com",
];

const ANSI_SEQUENCE_CASES: [AnsiSequenceCase; 5] = [
    AnsiSequenceCase {
        input: "\x1b]8;;https://example.com\x07link\x1b]8;;\x07",
        end: 25,
        width: 4,
    },
    AnsiSequenceCase {
        input: "\x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\",
        end: 26,
        width: 4,
    },
    AnsiSequenceCase {
        input: "\x1b]0;title\u{009c}ok",
        end: 11,
        width: 2,
    },
    AnsiSequenceCase {
        input: "\x1b]0;unterminated",
        end: 16,
        width: 0,
    },
    AnsiSequenceCase {
        input: "\x1b[38;5;196mhi",
        end: 11,
        width: 2,
    },
];

const MALFORMED_LINK_BOMBS: [(&str, &str); 6] = [
    ("](", " a b"),
    ("](<", "x"),
    ("](<", "x> b"),
    ("]( ", "a b"),
    ("](", "x \"a\" \"b\""),
    ("](<", "x\\>"),
];

const STREAM_HTML_DOCS: [&str; 6] = [
    "# Title\n\nParagraph with **bold**, `code`, [a [b](/b)](/a) and AT&amp;T.\n\n> quote\n> more\n\n- a\n- b\n",
    "\x60\x60\x60rust\n# not a heading\n\nlet x = 1;\n\x60\x60\x60\n\nAfter.\n",
    "| A | B |\n| --- | ---: |\n| 1 | 2 |\n\nTail paragraph without newline",
    "Setext\n======\n\n---\n\n<b>raw</b> & caf&eacute; &copy;\n",
    "# CRLF\r\n\r\nBody one.\r\n\r\n\x60\x60\x60\r\n# fenced\r\n\r\nline\r\n\x60\x60\x60\r\n\r\n# Tail\r\n",
    "- item\n  \x60\x60\x60\n  indented\n  \x60\x60\x60\n- two\n\n1. first\n2. second",
];

const GFM_FILTERED_TAGS: [&str; 9] = [
    "&lt;TITLE>",
    "&lt;TEXTAREA>",
    "&lt;STYLE>",
    "&lt;XMP>",
    "&lt;IFRAME>",
    "&lt;NOEMBED>",
    "&lt;NOFRAMES>",
    "&lt;SCRIPT>",
    "&lt;PLAINTEXT>",
];

const EVENT_TRACE_MARKERS: [&str; 41] = [
    "H1[",
    "<em>",
    "</em>",
    "<strong>",
    "<del>",
    "H2[",
    "Subhead 日本語",
    "C:\"a b\"",
    "L(1):\"https://example.com\"=\"Example\"",
    "/L",
    "L(0):\"javascript:alert(1)\"",
    "I(1):\"/i.png\"=\"t\"",
    "/I",
    "BR!",
    "A(u,1):\"https://example.com\"",
    "A(e,1):\"user@example.com\"",
    "A(a,1):\"mailto:m@b.c\"",
    "H:\"<b>\"",
    "Q(2)",
    "/Q(1)",
    "LI(B,first:tight,done)",
    "LI(B,next,todo)",
    "P(tight)[",
    "/L(B,2)",
    "LI(O(3),first:tight,none)",
    "LI(O(4),next,none)",
    "/L(O,1)",
    "LI(B,first:loose,none)",
    "P(loose)[",
    "HR\n",
    "<div>raw block</div>\\n",
    "\"md\":\"unclosed fence\\n\"",
    "A(w,1):\"www.example.com\"",
    "A(u,0):\"javascript:alert(1)\"",
    ",BR,",
    "RAW[",
    "CODE[0..0|",
    "\"indented\\n\"",
    "\"rust\":\"let x = 1\\n\"",
    "TBL[n:\"Plain\",l:\"Left\",c:\"Center\",r:\"Right\"]",
    "ROW(\"a\",\"`x|y`\",\"p\\\\|q\",\"9\")",
];

const MARKER_ONLY_QUOTE_TRACES: [(&str, &str); 9] = [
    ("> a\n>\n", "B{0@0..5:Q(1);1@2..3:P[2..3];2@5..5:/Q(1);}"),
    (
        "> a\r\n>\r\n",
        "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}",
    ),
    ("> a\n> \n", "B{0@0..6:Q(1);1@2..3:P[2..3];2@6..6:/Q(1);}"),
    (
        "> > a\n>\n",
        "B{0@0..7:Q(2);1@4..5:P[4..5];2@5..5:/Q(1);3@7..7:/Q(1);}",
    ),
    (">\n", "B{0@0..1:Q(1);1@1..1:/Q(1);}"),
    ("> a\n\n", "B{0@0..3:Q(1);1@2..3:P[2..3];2@3..3:/Q(1);}"),
    (
        "> - a\n>\n",
        "B{0@0..7:Q(1);1@2..5:LI;2@4..5:P[4..5];3@5..5:/L(1);4@7..7:/Q(1);}",
    ),
    (
        "- > a\n  >\n",
        "B{0@0..9:LI;1@2..9:Q(1);2@4..5:P[4..5];3@9..9:/Q(1);4@9..9:/L(1);}",
    ),
    (
        "> - > a\n>\n",
        "B{0@0..9:Q(1);1@2..7:LI;2@4..7:Q(1);3@6..7:P[6..7];4@7..7:/Q(1);5@7..7:/L(1);6@9..9:/Q(1);}",
    ),
];

const RESET_DOCS: [&str; 8] = [
    "\u{feff}# Intro *em*\r\n\r\nSee [r] and **bold**.\r\n\r\n[r]: https://example.com \"T\"\r\n",
    "Plain [r] without ref def here.\n",
    "> > nested\n> ```rust\n> unclosed fence",
    "```js\r\nconst x = 1\r\n```\r\n| A | B |\r\n| - | - |\r\n| 1 | 2 |\r\n",
    "bare cr\rline two\r",
    "",
    "\u{feff}BOM again\r\n---\r\n",
    "***a** ***b* [d][k]\n\n[k]: /ok\n",
];

const EMPTY_LIST_LOOSE_INPUTS: [&str; 14] = [
    "-\n\n- a\n",
    "-\n\n\n- a\n",
    "-\n\n\n\n- a\n",
    "-   \n\n\n- a\n",
    "-\n   \n\t\n- a\n",
    "-\n     \n     \n- a\n",
    "-\r\n\r\n\r\n- a\r\n",
    "-\r\r\r- a\r",
    "-\n\n\n  - a\n",
    "-\n\n\n   - a\n",
    "  -\n\n\n  - a\n",
    "  -\n\n\n- a\n",
    "*\n\n\n* a\n",
    "+\n\n\n+ a\n",
];

const EMPTY_LIST_NESTED_INNER_INPUTS: [&str; 3] = [
    "- a\n  + b\n  +\n\n\n  + c\n",
    "- a\n  + b\n  +\n\n     \n  + c\n",
    "- a\n  + b\n  +\n\n\n    + c\n",
];

const EMPTY_LIST_CLOSE_FOO_INPUTS: [&str; 5] = [
    "-\n\n  foo\n",
    "-\n\n\nfoo\n",
    "-\n\n\n  foo\n",
    "-\n\n\n   foo\n",
    "-\n  \n  \n  foo\n",
];

const EMPTY_LIST_CM_CASES: [(&str, &str); 38] = [
    (
        "- a\n-\n\n\n- b\n",
        "<ul>\n<li>\n<p>a</p>\n</li>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n",
    ),
    (
        "-\n\n\n-\n\n\n- a\n",
        "<ul>\n<li></li>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n",
    ),
    ("-\n\n\n", "<ul>\n<li></li>\n</ul>\n"),
    (
        "> -\n>\n>\n> - a\n",
        "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n",
    ),
    (
        "> -\n>   \n> \t\n> - a\n",
        "<blockquote>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</blockquote>\n",
    ),
    (
        "> -\n>\n\n> - a\n",
        "<blockquote>\n<ul>\n<li></li>\n</ul>\n</blockquote>\n<blockquote>\n<ul>\n<li>a</li>\n</ul>\n</blockquote>\n",
    ),
    (
        "1.\n\n\n2. a\n",
        "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n",
    ),
    (
        "1)\n\n\n2) a\n",
        "<ol>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n",
    ),
    (
        "3.\n\n\n9. a\n",
        "<ol start=\"3\">\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ol>\n",
    ),
    (
        "-\n\n\n* a\n",
        "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n",
    ),
    (
        "+\n\n\n- a\n",
        "<ul>\n<li></li>\n</ul>\n<ul>\n<li>a</li>\n</ul>\n",
    ),
    (
        "1.\n\n\n2) a\n",
        "<ol>\n<li></li>\n</ol>\n<ol start=\"2\">\n<li>a</li>\n</ol>\n",
    ),
    (
        "-\n\n\n1. a\n",
        "<ul>\n<li></li>\n</ul>\n<ol>\n<li>a</li>\n</ol>\n",
    ),
    (
        "1.\n\n\n- a\n",
        "<ol>\n<li></li>\n</ol>\n<ul>\n<li>a</li>\n</ul>\n",
    ),
    ("-\n- a\n", "<ul>\n<li></li>\n<li>a</li>\n</ul>\n"),
    ("-\n  foo\n", "<ul>\n<li>foo</li>\n</ul>\n"),
    (
        "- a\n\n\n- b\n",
        "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n",
    ),
    (
        "- a\n  + b\n  +\n\n\n  * c\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<ul>\n<li>c</li>\n</ul>\n</li>\n</ul>\n",
    ),
    (
        "- a\n  + b\n  +\n\n\n- d\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n<li>\n<p>d</p>\n</li>\n</ul>\n",
    ),
    (
        "- a\n\n  +\n\n\n  + b\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li></li>\n<li>\n<p>b</p>\n</li>\n</ul>\n</li>\n</ul>\n",
    ),
    (
        "1.\n   -\n\n\n   - a\n",
        "<ol>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ol>\n",
    ),
    (
        "1.\n   -\n\n\n2. a\n",
        "<ol>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ol>\n",
    ),
    (
        "+ * -\n\n\n    - a\n",
        "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n</li>\n</ul>\n",
    ),
    (
        "+ * -\n\n\n  * a\n",
        "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n</li>\n</ul>\n",
    ),
    (
        "+ * -\n\n\n+ a\n",
        "<ul>\n<li>\n<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n</li>\n</ul>\n</li>\n<li>\n<p>a</p>\n</li>\n</ul>\n",
    ),
    (
        "-\n\n\n    code\n",
        "<ul>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n",
    ),
    (
        "-\n\n\n    - a\n",
        "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n",
    ),
    (
        "  -\n\n\n    - a\n",
        "<ul>\n<li></li>\n</ul>\n<pre><code>- a\n</code></pre>\n",
    ),
    ("-\n\n\n# hi\n", "<ul>\n<li></li>\n</ul>\n<h1>hi</h1>\n"),
    (
        "-\n\n\n  > q\n",
        "<ul>\n<li></li>\n</ul>\n<blockquote>\n<p>q</p>\n</blockquote>\n",
    ),
    (
        "-\n\n\n  ```\n  x\n  ```\n",
        "<ul>\n<li></li>\n</ul>\n<pre><code>x\n</code></pre>\n",
    ),
    ("-\n\n\n- - -\n", "<ul>\n<li></li>\n</ul>\n<hr />\n"),
    (
        "- a\n  + b\n  +\n\n\n  para\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n",
    ),
    (
        "- a\n  + b\n  +\n\n\n    para\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<p>para</p>\n</li>\n</ul>\n",
    ),
    (
        "- a\n  + b\n  +\n\n\n      code\n",
        "<ul>\n<li>\n<p>a</p>\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n<pre><code>code\n</code></pre>\n</li>\n</ul>\n",
    ),
    (
        "- a\n  + b\n  +\n\n\npara\n",
        "<ul>\n<li>a\n<ul>\n<li>b</li>\n<li></li>\n</ul>\n</li>\n</ul>\n<p>para</p>\n",
    ),
    (
        "-\n  +\n\n\n\tfoo\n",
        "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<p>foo</p>\n</li>\n</ul>\n",
    ),
    (
        "-\n  +\n\n\n\t  foo\n",
        "<ul>\n<li>\n<ul>\n<li></li>\n</ul>\n<pre><code>foo\n</code></pre>\n</li>\n</ul>\n",
    ),
];

const ESCAPE_ATOMS: [&str; 22] = [
    "a", "w", " ", "\n", "&", "<", ">", "\"", "'", "\x00", ":", "@", "*", "_", "!", "[", "\\", "]",
    "`", "~", "é", "日",
];

const NAMED_ENTITY_ORACLE: [(&str, &str); 12] = [
    ("&amp;", "&"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&quot;", "\""),
    ("&apos;", "'"),
    ("&nbsp;", "\u{00a0}"),
    ("&copy;", "\u{00a9}"),
    ("&eacute;", "\u{00e9}"),
    ("&euro;", "\u{20ac}"),
    ("&mdash;", "\u{2014}"),
    ("&ngE;", "\u{2267}\u{0338}"),
    ("&AMP;", "&"),
];

const INVALID_ENTITIES: [&str; 10] = [
    "&",
    "&;",
    "&amp",
    "&notanentity;",
    "&#;",
    "&#x;",
    "&#X;",
    "&#12345678;",
    "&#x1234567;",
    "&#xZZ;",
];

const ALLOWED_SCHEMES: [&str; 3] = ["http", "https", "mailto"];
const BLOCKED_SCHEMES: [&str; 7] = [
    "javascript",
    "vbscript",
    "data",
    "file",
    "httpx",
    "ms-msdt",
    "web+evil",
];
const RELATIVE_URLS: [&str; 7] = [
    "",
    "/a/b",
    "//e.test/x",
    "#frag",
    "?a=1&b=2",
    "../p/q.md",
    "dir/file:name",
];
const CONTROL_BYTES: [u8; 6] = [0, 9, 10, 13, 31, 127];

const INLINE_SOUP_TOKENS: [&str; 28] = [
    "a",
    "b",
    " ",
    "\n",
    "*",
    "**",
    "_",
    "__",
    "~",
    "~~",
    "`",
    "``",
    "[",
    "]",
    "(",
    ")",
    "!",
    "<",
    ">",
    "&",
    "\\",
    "\"",
    "'",
    "javascript:x",
    "<script>",
    "<b>",
    "<!--",
    "é",
];

pub const SHORT_WORDS: [&str; 12] = [
    "alpha", "beta", "cat", "delta", "echo", "fox", "go", "hi", "ink", "jazz", "kite", "lamp",
];

const ANSI_NOISE: [&str; 5] = [
    "\x1b[31m",
    "\x1b[0m",
    "\x1b]0;title\x07",
    "\u{009b}32m",
    "\x07",
];

const FENCE_LANGS: [&str; 4] = ["", "rust", "txt", "blood"];
const FENCE_BODY_ATOMS: [&str; 8] = [
    "plain",
    "a < b & c > d",
    "\"q\" 's'",
    "``",
    "~~",
    "   ",
    "日本語",
    "x=1",
];

// Zero-allocation budget wrappers
fn budget_safe_url_bytes(u: &[u8]) -> bool {
    no_alloc(|| safe_url_bytes(u))
}

fn budget_html_special_at(bs: &[u8], from: usize, to: usize) -> usize {
    no_alloc(|| html_special_at(bs, from, to))
}

fn budget_is_plain_para_gfm(s: &[u8]) -> bool {
    no_alloc(|| is_plain_para_gfm(s))
}

fn budget_entity_lookup(bs: &[u8], amp: usize) -> (usize, Vec<u8>) {
    let mut text = Vec::with_capacity(6);
    let next = no_alloc(|| entity_lookup_into(bs, amp, &mut text));
    (next, text)
}

fn budget_flank_byte(s: &[u8], at: usize) -> u8 {
    no_alloc(|| flank_byte(s, at))
}

fn budget_is_angle_autolink(inner: &[u8]) -> bool {
    no_alloc(|| is_angle_autolink(inner))
}

fn budget_gfm_disallowed_tag(s: &[u8]) -> bool {
    no_alloc(|| gfm_disallowed_tag(s))
}

fn budget_indent(s: &[u8], pos: Column, limit: usize) -> Column {
    no_alloc(|| indent(s, pos, limit))
}

fn budget_thematic(s: &[u8], at: usize, ruled_out: &mut usize) -> bool {
    no_alloc(|| thematic(s, at, ruled_out))
}

fn budget_ans_width(s: &str) -> usize {
    no_alloc(|| ans_width(s))
}

// Test helpers and assertions
fn assert_html_cases(label: &str, cases: &[(&str, &str)]) {
    for i in 0..cases.len() {
        let (input, want) = cases[i];
        assert_eq_str(format!("{}[{}]", label, i), to_html(input), want)
    }
}

fn assert_html_contains(label: &str, cases: &[(&str, &str)]) {
    for i in 0..cases.len() {
        let (input, needle) = cases[i];
        let got = to_html(input);
        assert_msg(
            got.contains(needle),
            format!("{}[{}]: missing {} in {}", label, i, needle, got),
        )
    }
}

fn assert_clean_trace(label: &str, trace: &str) {
    assert_msg(
        !trace.contains(TRACE_FAULT_PREFIX),
        format!("{}: trace fault in {}", label, trace),
    )
}

#[track_caller]
fn assert_src_slice(src: &[u8], span: Span, want: &str) {
    assert!(span.start <= span.end, "inverted span {span:?} for {want}");
    assert!(
        span.end <= src.len(),
        "span end {} past the input for {want}",
        span.end
    );
    let got = from_utf8_lossy(&src[span.clone()]);
    assert!(got == want, "span {span:?}: got {got:?}, want {want:?}");
}

fn assert_balanced_inlines(label: &str, doc: &str, flavor: Flavor) {
    let raw: &[u8] = bytes_of(&doc);
    let mut faults: Vec<&str> = vec![];
    parse_events(doc, flavor, |batch, inlines| {
        if batch.sources.len() != batch.events.len() {
            faults.push("sources.len != events.len")
        } else {
            for i in 0..batch.events.len() {
                let src_span = batch.sources[i].clone();
                if src_span.start > src_span.end || src_span.end > raw.len() {
                    faults.push("event source span out of bounds")
                }
                let text_span: Option<Span> = match &batch.events[i] {
                    Block::Heading { text, .. } | Block::Para { text, .. } => Some(text.clone()),
                    _ => None,
                };
                if let Some(span) = text_span {
                    let mapped = batch.source_span(span.clone());
                    if mapped.start > mapped.end || mapped.end > raw.len() {
                        faults.push("text source span out of bounds")
                    }
                    let mut stack: Vec<OpenFrame> = vec![];
                    inlines.parse(span.slice(batch.text), |event| match event {
                        Inline::Open(tag) => stack.push(OpenFrame::InlineTag(tag)),
                        Inline::Close(tag) => match stack.pop() {
                            Some(OpenFrame::InlineTag(open_tag)) => {
                                if open_tag != tag {
                                    faults.push("mismatched Close tag")
                                }
                            }
                            Some(_) => faults.push("mismatched Close frame"),
                            None => faults.push("unmatched Close"),
                        },
                        Inline::Link { .. } => stack.push(OpenFrame::Link),
                        Inline::EndLink => {
                            if !(matches!(stack.pop(), Some(OpenFrame::Link))) {
                                faults.push("mismatched EndLink")
                            }
                        }
                        Inline::Image { .. } => stack.push(OpenFrame::Image),
                        Inline::EndImage if !(matches!(stack.pop(), Some(OpenFrame::Image))) => {
                            faults.push("mismatched EndImage")
                        }
                        _ => (),
                    });
                    if !stack.is_empty() {
                        faults.push("unclosed inline frame")
                    }
                }
            }
        }
    });
    if !faults.is_empty() {
        panic!(
            "{}",
            format!(
                "{}: {} (count {}) on {}",
                label,
                faults[0],
                faults.len(),
                doc
            )
        )
    }
}

fn stream_html_at(doc: &str, chunk: usize) -> Vec<u8> {
    let mut stream = HtmlStream::new(Options::plain());
    let mut out = Vec::<u8>::with_capacity(doc.len() * 2 + 64);
    let mut at = 0;
    while at < doc.len() {
        let end = at + min(doc.len() - at, chunk);
        out.push_str(stream.render(&doc[at..end]));
        at = end
    }
    out.push_str(stream.finish());
    out
}

fn push_cell_inlines(out: &mut Vec<u8>, inlines: &mut Inlines, prefix: &str, cell: &[u8]) {
    out.push_str(prefix);
    inlines.parse_cell(cell, |event| match event {
        Inline::Code(body) => {
            out.push_str("C:");
            push_quoted(out, body);
            out.push_str(";")
        }
        Inline::Text(body) => {
            out.push_str("T:");
            push_quoted(out, body);
            out.push_str(";")
        }
        _ => (),
    })
}

fn options_for_flavor(flavor: Flavor) -> Options {
    match flavor {
        Flavor::Document => Options::plain(),
        Flavor::CommonMark => Options::commonmark(),
        Flavor::Gfm => Options::gfm(),
    }
}

fn ending_text(ending: LineEnding) -> &'static str {
    match ending {
        LineEnding::Lf => "\n",
        LineEnding::Crlf => "\r\n",
        LineEnding::Cr => "\r",
    }
}

fn next_utf8_boundary(text: &str, start: usize) -> usize {
    let mut at = min(start, text.len());
    while !text.is_char_boundary(at) {
        at += 1
    }
    at
}

pub fn strip_ansi_words(rendered: &str) -> String {
    let mut out = Vec::<u8>::with_capacity(rendered.len());
    let mut i = 0;
    let mut pending_space = false;
    while i < rendered.len() {
        let byte = rendered.byte(i);
        if byte == 27 || byte == 0xc2 {
            let end = sequence_end(rendered, i);
            if end > i {
                i = end;
                continue;
            }
        }
        if byte == b' ' || byte == b'\n' || byte == b'\t' {
            if !out.is_empty() {
                pending_space = true
            }
        } else {
            if pending_space {
                out.push_byte(b' ');
                pending_space = false
            }
            out.push_byte(byte)
        }
        i += 1
    }
    out.to_str_lossy()
}

// Reference oracles and helpers
fn ref_needs_escape(byte: u8, kind: EscapeKind) -> bool {
    byte == 0
        || byte == b'&'
        || byte == b'<'
        || byte == b'>'
        || byte == b'"'
        || (matches!(kind, EscapeKind::Html) && byte == b'\'')
}

fn ref_escape_pos(bytes: &[u8], from: usize, to: usize, kind: EscapeKind) -> usize {
    let limit = min(to, bytes.len());
    let mut i = from;
    while i < limit {
        if ref_needs_escape(bytes[i], kind) {
            return i;
        }
        i += 1
    }
    limit
}

fn ref_escape_html(bytes: &[u8], kind: EscapeKind) -> String {
    let mut out = Vec::<u8>::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        if byte == 0 {
            out.push_str("\u{fffd}")
        } else if byte == b'&' {
            out.push_str("&amp;")
        } else if byte == b'<' {
            out.push_str("&lt;")
        } else if byte == b'>' {
            out.push_str("&gt;")
        } else if byte == b'"' {
            out.push_str("&quot;")
        } else if byte == b'\'' && matches!(kind, EscapeKind::Html) {
            out.push_str("&#39;")
        } else {
            out.push_byte(byte)
        }
    }
    out.to_str_lossy()
}

fn ref_is_plain_para_gfm(bytes: &[u8]) -> bool {
    for i in 0..bytes.len() {
        let byte = bytes[i];
        if byte != b'\n' && is_special(byte) {
            return false;
        }
        if ref_needs_escape(byte, EscapeKind::Xhtml) {
            return false;
        }
        if byte == b':' || byte == b'@' {
            return false;
        }
        if byte == b'w' && i > 0 && bytes[i - 1] == b'w' {
            return false;
        }
    }
    true
}

fn ref_scalar_utf8(codepoint: usize) -> String {
    let c = u32::try_from(codepoint).ok().and_then(char::from_u32);
    c.filter(|c| *c != '\0').unwrap_or('\u{fffd}').to_string()
}

fn ref_safe_url(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() && (bytes[i] <= b' ' || bytes[i] == 127) {
        i += 1
    }
    let mut scheme = Vec::<u8>::with_capacity(16);
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < b' ' || byte == 127 {
            i += 1;
            continue;
        }
        if byte == b'/' || byte == b'?' || byte == b'#' {
            return true;
        }
        if byte == b':' {
            let text = scheme.to_str_lossy();
            return text == "http" || text == "https" || text == "mailto";
        }
        let valid = if scheme.is_empty() {
            is_ascii_alpha(byte)
        } else {
            is_ascii_alnum(byte) || byte == b'+' || byte == b'-' || byte == b'.'
        };
        if !valid {
            return true;
        }
        scheme.push_byte(ascii_lower(byte));
        i += 1
    }
    true
}

fn ref_is_email_local(byte: u8) -> bool {
    let punct: &[u8] = b".!#$%&'*+/=?^_`{|}~-";
    is_ascii_alnum(byte) || find_byte(punct, 0, punct.len(), byte) < punct.len()
}

fn ref_is_angle_autolink(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    for &byte in bytes {
        if byte == b'>' {
            return false;
        }
    }
    let colon = find_byte(bytes, 0, bytes.len(), b':');
    if (2..=32).contains(&colon) && colon < bytes.len() && is_ascii_alpha(bytes[0]) {
        let mut scheme_ok = true;
        for i in 1..colon {
            let byte = bytes[i];
            if !(is_ascii_alnum(byte) || byte == b'+' || byte == b'.' || byte == b'-') {
                scheme_ok = false
            }
        }
        if scheme_ok {
            let mut body_ok = true;
            // CommonMark 2.3 replaces NUL with U+FFFD, so only 1..=32, DEL, and '<' are rejected.
            for i in (colon + 1)..bytes.len() {
                let byte = bytes[i];
                if (byte > 0 && byte <= 32) || byte == 127 || byte == b'<' {
                    body_ok = false
                }
            }
            if body_ok {
                return true;
            }
        }
    }
    let at = find_byte(bytes, 0, bytes.len(), b'@');
    if at == 0 || at + 1 >= bytes.len() {
        return false;
    }
    for i in 0..at {
        if !ref_is_email_local(bytes[i]) {
            return false;
        }
    }
    let mut label_start = at + 1;
    while label_start <= bytes.len() {
        let dot = find_byte(bytes, label_start, bytes.len(), b'.');
        let len = dot - label_start;
        if len == 0 || len > 63 {
            return false;
        }
        if !is_ascii_alnum(bytes[label_start]) {
            return false;
        }
        if !is_ascii_alnum(bytes[dot - 1]) {
            return false;
        }
        for i in label_start..dot {
            let byte = bytes[i];
            if !is_ascii_alnum(byte) && byte != b'-' {
                return false;
            }
        }
        if dot == bytes.len() {
            break;
        }
        label_start = dot + 1
    }
    true
}

fn ref_indent(bytes: &[u8], start: Column, limit: usize) -> Column {
    let mut at = start.at;
    let mut col = start.col;
    let mut spare = start.spare;
    let mut moved = 0;
    while moved < limit {
        if spare > 0 {
            spare -= 1;
            col += 1;
            moved += 1
        } else if at < bytes.len() && bytes[at] == b' ' {
            at += 1;
            col += 1;
            moved += 1
        } else if at < bytes.len() && bytes[at] == b'\t' {
            let width = 4 - (col % 4);
            at += 1;
            spare = width - 1;
            col += 1;
            moved += 1
        } else {
            break;
        }
    }
    Column { at, col, spare }
}

fn ref_code_span(raw: &str) -> String {
    let mut folded = Vec::<u8>::with_capacity(raw.len());
    let mut has_non_space = false;
    for i in 0..raw.len() {
        let byte = raw.byte(i);
        let out_byte = if byte == b'\n' { b' ' } else { byte };
        if out_byte != b' ' {
            has_non_space = true
        }
        folded.push_byte(out_byte)
    }
    let view = folded.view_of();
    let mut start: usize = 0;
    let mut end = view.len();
    if end >= 2 && has_non_space && view[0] == b' ' && view[end - 1] == b' ' {
        start = 1;
        end -= 1
    }
    ref_escape_html(&view[start..end], EscapeKind::Xhtml)
}

// Seeded generators
fn draw_length(t: &mut Tape) -> usize {
    let tier = LENGTH_TIERS[t.pick(LENGTH_TIERS.len())];
    match tier {
        LengthTier::Short => t.uint_span(0, 15),
        LengthTier::Lane => t.uint_span(16, 65),
        LengthTier::Staged => t.uint_span(66, 260),
        LengthTier::Long => t.uint_span(261, 400),
    }
}

pub fn draw_chunk_take(t: &mut Tape, remaining: usize, max_take: usize) -> usize {
    let cap = min(remaining, max_take);
    if cap <= 1 { cap } else { t.uint_span(1, cap) }
}

fn draw_escape_input(t: &mut Tape, target_atoms: usize) -> Vec<u8> {
    let mut out = Vec::<u8>::with_capacity(target_atoms * 2);
    if target_atoms == 0 {
        return out;
    }
    let sparse = t.bool();
    for _ in 0..target_atoms {
        if sparse && t.pick(8) != 0 {
            out.push_byte(if t.pick(6) == 0 { b'w' } else { b'a' })
        } else {
            out.push_str(ESCAPE_ATOMS[t.pick(ESCAPE_ATOMS.len())])
        }
    }
    out
}

fn draw_hex_digits(t: &mut Tape, count_digits: usize, shape: EntityShape) -> (String, usize) {
    let mut out = Vec::<u8>::with_capacity(count_digits);
    let mut value: usize = 0;
    for _ in 0..count_digits {
        let digit = t.pick(16);
        let ch = if matches!(shape, EntityShape::HexUpper) {
            b"0123456789ABCDEF"[digit]
        } else {
            b"0123456789abcdef"[digit]
        };
        out.push_byte(ch);
        value = value * 16 + digit
    }
    (out.to_str_lossy(), value)
}

fn draw_url_candidate(t: &mut Tape) -> Vec<u8> {
    let shape = URL_SHAPES[t.pick(URL_SHAPES.len())];
    let mut out = Vec::<u8>::with_capacity(32);
    let scheme = match shape {
        UrlShape::Relative => {
            out.push_str(RELATIVE_URLS[t.pick(RELATIVE_URLS.len())]);
            return out;
        }
        UrlShape::AllowedScheme => ALLOWED_SCHEMES[t.pick(ALLOWED_SCHEMES.len())],
        UrlShape::BlockedScheme => BLOCKED_SCHEMES[t.pick(BLOCKED_SCHEMES.len())],
        UrlShape::Obfuscated => {
            if t.bool() {
                ALLOWED_SCHEMES[t.pick(ALLOWED_SCHEMES.len())]
            } else {
                BLOCKED_SCHEMES[t.pick(BLOCKED_SCHEMES.len())]
            }
        }
    };
    if matches!(shape, UrlShape::Obfuscated) {
        let lead = t.uint_span(0, 3);
        for _ in 0..lead {
            if t.bool() {
                out.push_byte(b' ')
            } else {
                out.push_byte(CONTROL_BYTES[t.pick(CONTROL_BYTES.len())])
            }
        }
    }
    for i in 0..scheme.len() {
        let byte = scheme.byte(i);
        let cased = if is_ascii_lower(byte) && t.bool() {
            ascii_upper(byte)
        } else {
            byte
        };
        out.push_byte(cased);
        if matches!(shape, UrlShape::Obfuscated) && t.pick(3) == 0 {
            out.push_byte(CONTROL_BYTES[t.pick(CONTROL_BYTES.len())])
        }
    }
    out.push_str("://e.test/path");
    out
}

fn draw_autolink_candidate(t: &mut Tape) -> Vec<u8> {
    let shape = AUTOLINK_SHAPES[t.pick(AUTOLINK_SHAPES.len())];
    let mut out = Vec::<u8>::with_capacity(80);
    match shape {
        AutolinkShape::Uri => {
            let scheme_len = t.uint_span(2, 32);
            out.push_byte(if t.bool() { b'h' } else { b'H' });
            for _ in 1..scheme_len {
                let pool = "a0+-.";
                out.push_byte(pool.byte(t.pick(pool.len())))
            }
            out.push_str("://example.test/a$b")
        }
        AutolinkShape::Email => {
            let local_len = t.uint_span(1, 8);
            let local_pool = "ab01.+_-!$~";
            for _ in 0..local_len {
                out.push_byte(local_pool.byte(t.pick(local_pool.len())))
            }
            out.push_byte(b'@');
            let labels = t.uint_span(1, 3);
            for li in 0..labels {
                if li > 0 {
                    out.push_byte(b'.')
                }
                let len = if t.pick(4) == 0 {
                    63
                } else {
                    t.uint_span(1, 10)
                };
                out.push_byte(b'a');
                if len >= 2 {
                    for _ in 1..(len - 1) {
                        out.push_byte(if t.pick(4) == 0 { b'-' } else { b'b' })
                    }
                    out.push_byte(b'9')
                }
            }
        }
        AutolinkShape::BadUri => {
            let pool: [&str; 5] = ["a:x", "1ab:x", "http://a b", "http://a<b", "http://a>b"];
            if t.pick(6) == 0 {
                out.push_str(repeat("a", 33));
                out.push_str(":x")
            } else {
                out.push_str(pool[t.pick(pool.len())])
            }
        }
        AutolinkShape::BadEmail => {
            if t.pick(4) == 0 {
                out.push_str("a@");
                out.push_str(repeat("b", 64))
            } else {
                let pool: [&str; 6] = ["@a", "a@", "a@-b.c", "a@b-.c", "a@b..c", "a@b@c"];
                out.push_str(pool[t.pick(pool.len())])
            }
        }
    }
    out
}

pub fn draw_markdown_doc(t: &mut Tape, block_count: usize) -> String {
    let mut out = Vec::<u8>::with_capacity(block_count * 48);
    if t.pick(4) == 0 {
        out.push_str("\u{feff}")
    }
    let mut ref_id: usize = 0;
    for _ in 0..block_count {
        let shape = BLOCK_SHAPES[t.pick(BLOCK_SHAPES.len())];
        let word = if matches!(shape, BlockShape::Rule) {
            ""
        } else {
            SHORT_WORDS[t.pick(SHORT_WORDS.len())]
        };
        match shape {
            BlockShape::Heading => {
                let level = t.uint_span(1, 6);
                out.push_str(repeat("#", level));
                out.push_str(format!(" {} 日本\n\n", word))
            }
            BlockShape::Paragraph => {
                out.push_str(format!("See *{}* and `x < y` & **ok** 🌿.\n\n", word))
            }
            BlockShape::Quote => out.push_str(format!("> {}\n> second line\n\n", word)),
            BlockShape::BulletList => out.push_str(format!("- [x] {}\n- [ ] next\n\n", word)),
            BlockShape::OrderedList => {
                let start = t.uint_span(1, 5);
                out.push_str(format!("{}. {}\n{}. more\n\n", start, word, start + 1))
            }
            BlockShape::Fence => out.push_str(format!("```txt\n# {}\na < b\n```\n\n", word)),
            BlockShape::Rule => out.push_str("---\n\n"),
            BlockShape::Table => {
                out.push_str(format!("| A | B |\n| :--- | ---: |\n| {} | 1 |\n\n", word))
            }
            BlockShape::RefPair => {
                out.push_str(format!(
                    "Go [r{}] now.\n\n[r{}]: /p/{}\n\n",
                    ref_id, ref_id, word
                ));
                ref_id += 1
            }
        }
    }
    out.to_str_lossy()
}

pub fn draw_mixed_endings(t: &mut Tape, lf_doc: &str) -> String {
    let mut out = Vec::<u8>::with_capacity(lf_doc.len() * 2);
    let mut prev_bare_cr = false;
    for i in 0..lf_doc.len() {
        let byte = lf_doc.byte(i);
        if byte == b'\n' {
            // Avoid emitting LF right after a bare CR, which would fuse two breaks into one CRLF.
            let ending: LineEnding = if prev_bare_cr {
                if t.bool() {
                    LineEnding::Cr
                } else {
                    LineEnding::Crlf
                }
            } else {
                LINE_ENDINGS[t.pick(LINE_ENDINGS.len())]
            };
            out.push_str(ending_text(ending));
            prev_bare_cr = matches!(ending, LineEnding::Cr)
        } else {
            out.push_byte(byte);
            prev_bare_cr = false
        }
    }
    out.to_str_lossy()
}

// Deterministic tests
/// block HTML renders paragraphs, headings, breaks, fences, quotes, lists, and tables
#[test]
fn block_html_renders_paragraphs_headings_breaks_fences_quotes_lists_and_tables() {
    assert_html_cases("block", &HTML_BLOCK_CASES);
    assert_html_contains("block-contains", &HTML_BLOCK_CONTAINS);
    assert!(!has(to_html("#"), "id="));
    assert!(!has(to_html("--"), "<hr>"));
    assert_eq_str(
        "no-heading-id",
        to_html_with(
            "# Hi",
            Options {
                heading_ids: false,
                ..Options::plain()
            },
        ),
        "<h1>Hi</h1>\n",
    );
    assert_eq_str(
        "nested-list",
        to_html("- a\n  - b\n- c"),
        "<ul>\n<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n<li>c</li>\n</ul>\n",
    );

    let loose = to_html("- a\n\n- b");
    assert!(has(&loose, "<li><p>a</p>"));
    assert!(has(&loose, "<li><p>b</p>"));

    let table = to_html("| a | b |\n|:--|--:|\n| 1 | 2 |");
    assert!(has(&table, "<table>"));
    assert!(has(&table, "<th style=\"text-align: left\">a</th>"));
    assert!(has(&table, "<th style=\"text-align: right\">b</th>"));
    assert!(has(&table, "<td style=\"text-align: right\">2</td>"));

    let quote_prefix = "> > > x\n> >\n> > - a\n> > - b\n>\n> y";
    assert_eq_str(
        "quote-prefix-list",
        common(quote_prefix),
        "<blockquote>\n<blockquote>\n<blockquote>\n<p>x</p>\n</blockquote>\n<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n</blockquote>\n<p>y</p>\n</blockquote>\n",
    )
}

/// inline HTML renders emphasis, tildes, code spans, breaks, escapes, and raw HTML
#[test]
fn inline_html_renders_emphasis_tildes_code_spans_breaks_escapes_and_raw_html() {
    assert_html_cases("inline", &HTML_INLINE_CASES);
    assert!(has(
        to_html("| ~~~a~~~ |\n|---|\n| ~~~b~~ c ~~ |"),
        "<th>~<del>a</del>~</th>"
    ));
    assert_eq_str(
        "unsafe-html",
        to_html_with(
            "<b>hi</b>",
            Options {
                unsafe_html: true,
                ..Options::plain()
            },
        ),
        "<p><b>hi</b></p>\n",
    );
    for i in 0..COMMONMARK_INLINE_CASES.len() {
        let (input, want) = COMMONMARK_INLINE_CASES[i];
        assert_eq_str(format!("cm-inline[{}]", i), common(input), want)
    }
}

/// links, images, autolinks, and URL allowlist enforce CommonMark and safe schemes
#[test]
fn links_images_autolinks_and_url_allowlist_enforce_commonmark_and_safe_schemes() {
    assert_html_cases("link", &HTML_LINK_CASES);
    assert_html_contains("link-contains", &HTML_LINK_CONTAINS);
    for i in 0..HTML_LINK_ABSENT.len() {
        let (input, forbidden) = HTML_LINK_ABSENT[i];
        let got = to_html(input);
        assert_msg(
            !got.contains(forbidden),
            format!("link-absent[{}]: found {} in {}", i, forbidden, got),
        )
    }

    assert!(!safe_url("\x7fjavascript:alert(1)"));
    assert!(!safe_url("java\x7fscript:alert(1)"));
    assert!(safe_url("https://e.test/ok"));
    assert!(safe_url("http://e.test/ok"));
    assert!(safe_url("mailto:a@b.c"));
    assert!(safe_url(""));

    let mixed = "[bad](a b) [b2](https://e.test \"a\" \"b\") [b3](https://e.test \"abc\\\") [ok1](<a\\>b>) [ok2](<https://e.test/a)b>) [ok3](https://e.test \"a\\\\\") [b4](<a<b>) [b5](<x>\"t\")";
    let rendered = to_html(mixed);
    assert!(has(&rendered, "<a href=\"a&gt;b\">ok1</a>"));
    assert!(has(&rendered, "<a href=\"https://e.test/a)b\">ok2</a>"));
    assert!(has(
        &rendered,
        "<a href=\"https://e.test\" title=\"a\\\">ok3</a>"
    ));
    for rejected in [">b2</a>", ">b3</a>", ">b4</a>", ">b5</a>"] {
        assert!(!has(&rendered, rejected))
    }
}

/// is_angle_autolink matches CommonMark 6.5 URI and email bodies
#[test]
fn is_angle_autolink_matches_commonmark_6_5_uri_and_email_bodies() {
    for valid in ANGLE_AUTOLINK_VALID {
        assert_msg(
            is_angle_autolink(valid),
            format!("expected valid autolink: {}", valid),
        )
    }
    for invalid in ANGLE_AUTOLINK_INVALID {
        assert_msg(
            !is_angle_autolink(invalid),
            format!("expected invalid autolink: {}", invalid),
        )
    }
    let label_63 = format!("a@{}", repeat("b", 63));
    let label_64 = format!("a@{}", repeat("b", 64));
    assert!(is_angle_autolink(&label_63));
    assert!(!is_angle_autolink(&label_64));
    let scheme_32 = format!("{}:x", repeat("s", 32));
    let scheme_33 = format!("{}:x", repeat("s", 33));
    assert!(is_angle_autolink(&scheme_32));
    assert!(!is_angle_autolink(&scheme_33))
}

/// ANSI rendering styles blocks, wraps, strips controls, and skips OSC and CSI sequences
#[test]
fn ansi_rendering_styles_blocks_wraps_strips_controls_and_skips_osc_and_csi_sequences() {
    let styled = to_ansi("# T\n\n- *a*\n\n\x60x\x60", 40);
    for token in ["\x1b[1m", "• ", "\x1b[3m", "\x1b[36m"] {
        assert!(has(&styled, token))
    }
    let evil = to_ansi("before \x1b[31mred\x1b]0;t\x07 after", 80);
    assert!(!has(&evil, "\x1b[31m"));
    assert!(!has(&evil, "\x1b]"));

    let quoted = to_ansi("> a", 40);
    assert!(has(&quoted, "│"));
    assert!(has(&quoted, "a"));
    assert!(has(to_ansi("---", 40), "───"));
    assert!(has(
        to_ansi("\x60\x60\x60\nx\n\x60\x60\x60", 40),
        "\x1b[2m  x"
    ));

    let table = to_ansi("| a | b |\n|:--|--:|\n| xx | 1 |", 40);
    assert!(has(&table, "│"));
    assert!(has(&table, "xx │ 1"));
    let wrapped = to_ansi(repeat("word ", 20), 20);
    assert!(count(&wrapped, "\n") > 3);

    let wide = to_ansi(
        "| 日本語のとても長い見出し | b |\n|---|---|\n| 値 | 1 |",
        12,
    );
    let lines = lines_views(&wide);
    assert!(lines.len() == 3);
    assert!(has(lines[0], "日本語の\x1b[0m"));
    assert!(!has(lines[0], "と"));
    assert!(has(lines[0], " │ "));
    assert!(has(lines[0], "b"));
    assert!(has(lines[1], "─┼─"));
    assert!(has(lines[2], "値"));
    assert!(has(lines[2], " │ "));
    assert!(has(lines[2], "1"));
    for line in lines {
        assert!(ans_width(line) == 12)
    }

    let c1 = to_ansi("a \u{9b}31mred \u{9d}0;t\u{7} b", 80);
    assert!(!has(&c1, "\u{9b}"));
    assert!(!has(&c1, "\u{9d}"));
    assert!(has(&c1, "red"));
    assert!(has(
        to_ansi("\x60\x60\x60\na\nb\n\x60\x60\x60", 40),
        "  a\n  b"
    ));

    for entry in ANSI_SEQUENCE_CASES {
        assert!(sequence_end(entry.input, 0) == entry.end);
        assert!(ans_width(entry.input) == entry.width)
    }
    assert_eq_str(
        "ans-fit-osc",
        ans_fit("\x1b]8;;https://example.com\x07link\x1b]8;;\x07", 2),
        "\x1b]8;;https://example.com\x07li\x1b[0m",
    )
}

/// adversarial and deep inputs stay bounded and linear in steps and output size
#[test]
fn adversarial_and_deep_inputs_stay_bounded_and_linear_in_steps_and_output_size() {
    let deep = to_html(concat(repeat("> ", 500), "x"));
    assert!(has(&deep, "x"));
    assert!(count(&deep, "<blockquote>") == 500);
    let quotes = repeat("> ", 40);
    let open_quotes = repeat("<blockquote>\n", 40);
    let close_quotes = repeat("</blockquote>\n", 40);
    assert_eq_str(
        "nested-40",
        common(format!("{}deep", quotes)),
        format!("{}<p>deep</p>\n{}", open_quotes, close_quotes),
    );

    assert!(has(to_html(repeat("[", 20_000)), "[["));
    assert!(has(to_html(concat("a", repeat("*", 20_000))), "***"));
    assert!(to_html(concat("a", repeat("\x60", 20_000))).len() > 20_000);
    assert!(to_html(repeat("a](", 10_000)).len() > 30_000);
    assert!(to_html(repeat("|a", 10_000)).len() > 20_000);

    let unclosed_links = concat(repeat("[a](", 200_000), ")");
    assert!(to_html(&unclosed_links).len() > 700_000);
    let mixed_delims = concat(repeat("*b ", 100_000), repeat("a_ ", 100_000));
    assert!(to_html(&mixed_delims).len() > 500_000);
    assert!(to_html(repeat("<", 600_000)).len() > 600_000);

    let depth = 2000;
    let opens = repeat("[", depth);
    let closes = repeat(")", depth);
    for (middle, tail) in MALFORMED_LINK_BOMBS {
        let input = concat(concat(&opens, repeat(middle, depth)), concat(tail, &closes));
        assert!(html_within_25m(&input).len() > input.len())
    }

    let header = concat(repeat("|a", 2000), "|\n");
    let separator = concat(repeat("|-", 2000), "|\n");
    let rows = repeat("|x|\n", 2000);
    let bomb = concat(concat(&header, &separator), &rows);
    let bomb_html = html_within_25m(&bomb);
    let bomb_ansi = ansi_within_25m(&bomb, 80);
    assert!(bomb_html.len() < bomb.len() * 12);
    assert!(bomb_ansi.len() < bomb.len() * 12);
    assert!(has(&bomb_html, "<td>x</td>"));
    assert!(has(&bomb_ansi, "x"));
    assert!(count(to_html("| a | b | c |\n|---|---|---|\n| 1 |"), "<td>") == 3)
}

/// HtmlStream matches to_html across fixed and mixed chunk splits and flushes closed blocks
#[test]
fn htmlstream_matches_to_html_across_fixed_and_mixed_chunk_splits_and_flushes_closed_blocks() {
    let chunk_sizes: [usize; 6] = [1, 2, 3, 5, 7, 13];
    for i in 0..STREAM_HTML_DOCS.len() {
        let doc = STREAM_HTML_DOCS[i];
        let want = to_html(doc);
        for chunk in chunk_sizes {
            let got = stream_html_at(doc, chunk);
            assert!(eq(got.view_of(), &want))
        }
        let mut t = Tape::fresh(0x9e37_79b9_7f4a_7c15 + i);
        for _ in 0..24 {
            let mut hs = HtmlStream::new(Options::plain());
            let mut out = Vec::<u8>::with_capacity(doc.len() * 2 + 64);
            let mut at = 0;
            while at < doc.len() {
                let end = at + draw_chunk_take(&mut t, doc.len() - at, 13);
                out.push_str(hs.render(&doc[at..end]));
                at = end
            }
            out.push_str(hs.finish());
            assert!(eq(out.view_of(), &want))
        }
    }

    let mut stream = HtmlStream::new(Options::plain());
    assert_eq_str(
        "flush-fence",
        stream.render("\x60\x60\x60\nx\n\x60\x60\x60\n"),
        "<pre><code>x</code></pre>\n",
    );
    assert_eq_str("hold-hello", stream.render("hello"), "");
    assert_eq_str("hold-world", stream.render(" world"), "");
    assert_eq_str("finish-tail", stream.finish(), "<p>hello world</p>\n");
    assert_eq_str("finish-again", stream.finish(), "");

    let nested = "[a *[b **c**](/b)* d](/a)";
    let nested_want = to_html(nested);
    assert!(eq(stream_html_at(nested, 1).view_of(), &nested_want));
    assert!(has(
        &nested_want,
        "[a <em><a href=\"/b\">b <strong>c</strong></a></em> d](/a)"
    ))
}

/// Out reuse, malformed UTF-8 replacement, and Renderer bookmark replay match expected output
#[test]
fn out_reuse_malformed_utf_8_replacement_and_renderer_bookmark_replay_match_expected_output() {
    let src = "\u{feff}# Test\r\n\r\n[🌿][ref]\r\n\r\n- list\n  - two\n\n| [ref] | c |\r\n| :--- | ---: |\r\n| www.a.b | x |\n\n[ref]: /ok";
    let input: &[u8] = bytes_of(&src);
    let expected = to_html_with(src, Options::gfm());
    assert!(has(&expected, "<h1>Test</h1>\n"));
    assert!(count(&expected, "href=\"/ok\"") == 2);
    for cut in 0..=input.len() {
        let mut renderer = Renderer::html(Options::gfm());
        let mut out = Out::new(512);
        renderer.feed(&input[0..cut], &mut out);
        let written = out.view_of().len();
        let point = begin_index(&mut renderer);
        renderer.feed(&input[cut..input.len()], &mut out);
        assert!(out.view_of().len() == written);
        rewind(&mut renderer, point);
        renderer.feed(&input[cut..input.len()], &mut out);
        renderer.finish_into(&mut out);
        assert_eq_str(format!("bookmark-{}", cut), out.finish(), &expected)
    }

    let mut reused = Out::new(0);
    reused.raw(repeat("abc", 45_000));
    assert!(reused.view_of().len() == 135_000);
    reused.clear();
    assert!(reused.view_of().is_empty());
    reused.num(1234);
    reused.raw("!");
    assert_eq_str("out-reuse", reused.finish(), "1234!");

    let mut bad_renderer = Renderer::html(Options::commonmark());
    let mut bad_out = Out::new(16);
    bad_renderer.feed(b"hi\xff!\n\n", &mut bad_out);
    bad_renderer.finish_into(&mut bad_out);
    assert_eq_str("bad-utf8", bad_out.finish(), "<p>hi\u{fffd}!</p>\n")
}

/// large render_text with deferred references matches indexed output across chunk boundaries
#[test]
fn large_render_text_with_deferred_references_matches_indexed_output_across_chunk_boundaries() {
    let pad = repeat("plain paragraph line without specials\n\n", 2000);
    let pad_no_nl = repeat("x", 70_000);
    let pad_crlf = repeat("line with crlf\r\n", 4500);
    let pad_open = repeat("paragraph continuation line\n", 2400);
    let pad_a = repeat("a", 65_520);
    let pad_b = repeat("b\n\n", 21_800);
    let cases: [String; 8] = [
        format!("[late]\n\n{}[late]: /end \"End\"\n", pad),
        format!("[none]\n\n{}no definition marker here\n", pad),
        format!("[late]\n\n{}```\n[late]: /fenced\n```\n", pad),
        format!("[late]\n\n{}[late]: /not-interrupting\n", pad_open),
        format!("[late]\r\n\r\n{}[late]: /crlf\r\n", pad_crlf),
        format!("[late]\n\n{}\n\n[late]: /after-long-line\n", pad_no_nl),
        format!("[late]\n\n{}\n\n[late]: /near-64k {}\n", pad_a, pad_no_nl),
        format!("[late]\n\n{}[late]: /open\n{}\n", pad_b, pad_open),
    ];
    for doc in cases {
        assert!(
            to_html_with(&doc, Options::commonmark())
                == render_indexed(&doc, Renderer::html(Options::commonmark()))
        );
        assert!(
            to_html_with(&doc, Options::gfm())
                == render_indexed(&doc, Renderer::html(Options::gfm()))
        )
    }

    // ANSI strips control sequences before parsing, so `]\x1b[0m:` still forms a definition.
    let ansi_doc = format!("[late]\n\n{}[late]\u{001b}[0m: /ansi\n", pad);
    assert!(
        to_ansi(&ansi_doc, 80) == render_indexed(ansi_doc, Renderer::ansi(80, Flavor::Document))
    )
}

/// staged HTML escape, plain table rollback, raw tagfilter, refs, fence bulk, and ANSI fast paths match expected output
#[test]
fn staged_html_escape_plain_table_rollback_raw_tagfilter_refs_fence_bulk_and_ansi_fast_paths_match_expected_output()
 {
    let plain_rows = repeat(
        "| alpha_worker_01234567890123w | beta_value_0123456789 | gamma |\n",
        36,
    );
    let table = format!(
        "| A | B | C |\n| :--- | :---: | ---: |\n{}| ok | *em* | end |\n| esc \\| pipe | x | y |\n| see | www.example.com | z |\n| short |\n| a | b | c | extra |\n",
        plain_rows
    );
    let table_html = to_html_with(&table, Options::gfm());
    assert!(has(&table_html, "<em>em</em>"));
    assert!(has(&table_html, "esc | pipe"));
    assert!(has(&table_html, "href=\"http://www.example.com\""));
    assert!(has(&table_html, "alpha_worker_01234567890123w"));
    assert!(!has(&table_html, "extra"));
    assert!(table_html == render_indexed(table, Renderer::html(Options::gfm())));

    let esc_body = repeat("a<b&c>d\"e'f0123456789abcdef\n", 120);
    let long_esc = format!("```txt\n{}```\n", esc_body);
    assert!(has(
        to_html_with(&long_esc, Options::gfm()),
        "a&lt;b&amp;c&gt;d&quot;e'f"
    ));
    assert!(has(
        to_html_with(&long_esc, Options::plain()),
        "a&lt;b&amp;c&gt;d&quot;e&#39;f"
    ));

    let unsafe_gfm = Options {
        flavor: Flavor::Gfm,
        unsafe_html: true,
        heading_ids: false,
    };
    let raw_doc = "<TITLE>t</TITLE><TEXTAREA>a</TEXTAREA><STYLE>s</STYLE><XMP>x</XMP><IFRAME>i</IFRAME><NOEMBED>e</NOEMBED><NOFRAMES>f</NOFRAMES><SCRIPT>j</SCRIPT><PLAINTEXT>p\n\n<DIV>ok</DIV>\n\n<pRe>keep</PrE>\n";
    let raw_out = to_html_with(raw_doc, unsafe_gfm);
    for tag in GFM_FILTERED_TAGS {
        assert!(has(&raw_out, tag))
    }
    assert!(has(&raw_out, "<DIV>ok</DIV>"));
    assert!(has(&raw_out, "<pRe>keep</PrE>"));

    let key_128 = repeat("a", 128);
    let key_129 = repeat("b", 129);
    let ref_doc = format!(
        "[{}] [{}] [Foo  \n Bar] [Caf\u{00e9}]\n\n[{}]: /one\n[{}]: /dup\n[{}]: /two\n[foo bar]: /three\n[caf\u{00e9}]: /four\n",
        key_128, key_129, key_128, key_128, key_129
    );
    let ref_out = to_html_with(&ref_doc, Options::gfm());
    assert!(has(&ref_out, "href=\"/one\""));
    assert!(!has(&ref_out, "/dup"));
    assert!(has(&ref_out, "href=\"/two\""));
    assert!(has(&ref_out, "href=\"/three\""));
    assert!(has(&ref_out, "href=\"/four\""));

    // Fence bulk copy: 0 to 3 leading spaces, tab indent, CRLF mid-fence, and 17-byte chunk splits.
    let fence_doc = "```\nplain\n one\n  two\n   three\n\ttab\n  `` not close\n   ```\n\n~~~\r\ncrlf\r\n~~~\r\n";
    let fence_want = to_html_with(fence_doc, Options::gfm());
    assert!(fence_want == render_indexed(fence_doc, Renderer::html(Options::gfm())));
    let mut fence_out = Out::new(256);
    let mut fence_renderer = Renderer::html(Options::gfm());
    let fence_bytes: &[u8] = bytes_of(&fence_doc);
    let mut at = 0;
    while at < fence_bytes.len() {
        let end = at + min(fence_bytes.len() - at, 17);
        fence_renderer.feed(&fence_bytes[at..end], &mut fence_out);
        at = end
    }
    fence_renderer.finish_into(&mut fence_out);
    assert_eq_str("fence-bulk-17", fence_out.finish(), &fence_want);

    let ww_lane = format!("{} www.example.com", repeat("a", 30));
    for (sample, capacity) in [(ww_lane.as_str(), 128usize), ("hello \nworld", 64)] {
        let mut out = Out::new(capacity);
        let mut renderer = Renderer::ansi(80, Flavor::Gfm);
        renderer.feed(sample, &mut out);
        renderer.finish_into(&mut out);
        assert!(out.finish() == render_indexed(sample, Renderer::ansi(80, Flavor::Gfm)))
    }

    let narrow = to_ansi(
        "| HeadOne | HeadTwo |\n| --- | ---: |\n| plain | **bold** |\n",
        8,
    );
    let narrow_lines = lines_views(&narrow);
    assert!(narrow_lines.len() == 3);
    assert!(has(narrow_lines[0], "Hea\x1b[0m"));
    assert!(!has(narrow_lines[0], "Head"));
    assert!(has(narrow_lines[0], " │ "));
    assert!(narrow_lines[1] == "────┼────");
    assert!(has(narrow_lines[2], "pla\x1b[0m"));
    assert!(!has(narrow_lines[2], "plain"));
    assert!(has(narrow_lines[2], "\x1b[1mbol\x1b[0m"));
    assert!(!has(narrow_lines[2], "bold"));
    // Two columns clamp to the 3-cell floor plus the 3-cell separator (width 9).
    for line in narrow_lines {
        assert!(ans_width(line) == 9)
    }
}

/// EventStream matches parse_events across chunk splits for all block and inline kinds
#[test]
fn eventstream_matches_parse_events_across_chunk_splits_for_all_block_and_inline_kinds() {
    let mut doc_buf = Vec::<u8>::new();
    doc_buf.push_str("\u{feff}# Title *em* **strong** ~~del~~\r\n\r\n");
    doc_buf.push_str("Subhead 日本語\r\n---\r\n\r\n");
    doc_buf . push_str ( "Para with ` a\nb `, &amp;, \\*, [ref][r], [bad](javascript:alert(1)), ![alt *🌿*](/i.png \"t\")  \r\n" ) ;
    doc_buf . push_str ( "and <https://example.com> <javascript:alert(1)> <user@example.com> mailto:m@b.c www.example.com and <b>tag</b>.\r\n\r\n" ) ;
    doc_buf.push_str("> > nested quote\n> lazy\n>\n> outer\n\n");
    doc_buf.push_str("- [x] done\n- [ ] todo\n  - nested\n\n3. three\n4. four\n\n");
    doc_buf.push_str("- loose a\n\n- loose b\n\n");
    doc_buf.push_str("---\n\n");
    doc_buf.push_str("<div>raw block</div>\n\n");
    doc_buf.push_str("    indented\n\n");
    doc_buf.push_str("```rust\nlet x = 1\n```\n\n");
    doc_buf.push_str("| Plain | Left | Center | Right |\n");
    doc_buf.push_str("| --- | :--- | :---: | ---: |\n");
    doc_buf.push_str("| a | `x|y` | p\\|q | 9 |\n\n");
    doc_buf.push_str("[r]: https://example.com \"Example\"\n\n");
    doc_buf.push_str("~~~md\nunclosed fence");
    let doc = doc_buf.to_str_lossy();

    let mut one_shot = Vec::<u8>::with_capacity(doc.len() * 4 + 128);
    parse_events(&doc, Flavor::Gfm, |batch, inlines| {
        push_batch_trace(&mut one_shot, inlines, &batch)
    });
    let want = one_shot.to_str_lossy();
    assert_clean_trace("one-shot", &want);

    for marker in EVENT_TRACE_MARKERS {
        assert_msg(
            has(&want, marker),
            format!("missing event marker: {}", marker),
        )
    }

    let sizes: [usize; 8] = [1, 2, 3, 5, 7, 13, 64, doc.len() + 10];
    for size in sizes {
        let got = stream_events_trace(&doc, Flavor::Gfm, size);
        assert!(got == want)
    }

    assert!(stream_events_trace("", Flavor::Gfm, 1).is_empty());
    assert!(stream_events_trace("   \r\n\t\n\r", Flavor::Gfm, 1).is_empty());

    let sample: &[u8] = b"abcdef";
    let oob = Span { start: 4, end: 99 };
    let inverted = Span { start: 5, end: 2 };
    assert!(oob.slice(sample).is_empty());
    assert!(inverted.is_empty());
    assert!(inverted.is_empty());
    assert!(inverted.slice(sample).is_empty())
}

/// EventStream preserves ANSI escapes, long delimiters, table cells, bookmarks, and empty chunks
#[test]
fn eventstream_preserves_ansi_escapes_long_delimiters_table_cells_bookmarks_and_empty_chunks() {
    let ansi_trace = stream_events_trace("hi \u{001b}[31mred\u{001b}[0m\n", Flavor::Document, 2);
    assert!(has(&ansi_trace, "\u{001b}[31mred\u{001b}[0m"));

    // Flanking delimiter runs longer than 64 bytes emit as a single Text event.
    let stars = repeat("*", 80);
    assert!(has(
        stream_events_trace(format!("a {}b", stars), Flavor::CommonMark, 7),
        format!("[T:\"a \",T:\"{}\",T:\"b\"]", stars)
    ));
    assert!(has(
        stream_events_trace(format!("a{}", stars), Flavor::CommonMark, 7),
        format!("[T:\"a\",T:\"{}\"]", stars)
    ));

    let table_doc = format!(
        "| `a \\| b` |\n|---|\n| `x \\| y` and z \\| w |\n| x \\| {}b |\n",
        stars
    );
    let mut cell_out = Vec::<u8>::new();
    parse_events(&table_doc, Flavor::Gfm, |batch, inlines| {
        for event in batch.events {
            if let Block::Table {
                text,
                columns,
                body,
            } = event
            {
                let table = text.slice(batch.text);
                for col_index in columns.clone() {
                    push_cell_inlines(
                        &mut cell_out,
                        inlines,
                        "H:",
                        batch.columns[col_index].cell.slice(table),
                    )
                }
                let mut at = *body;
                let mut spans: Vec<Span> = vec![];
                while at < table.len() {
                    let newline = find_byte(table, at, table.len(), b'\n');
                    let row = &table[at..newline];
                    split_table_row(row, &mut spans);
                    for span in &spans {
                        push_cell_inlines(&mut cell_out, inlines, "B:", span.slice(row))
                    }
                    at = if newline < table.len() {
                        newline + 1
                    } else {
                        table.len()
                    }
                }
            }
        }
    });
    let cell_trace = cell_out.to_str_lossy();
    assert_clean_trace("cell-trace", &cell_trace);
    assert!(has(&cell_trace, "H:C:\"a | b\";"));
    assert!(has(&cell_trace, "B:C:\"x | y\";T:\" and z | w\";"));
    assert!(has(
        &cell_trace,
        format!("B:T:\"x | \";T:\"{}\";T:\"b\";", stars)
    ));

    let info_trace = stream_events_trace("``` c\\+\\+\nbody\n```\n", Flavor::Gfm, 3);
    assert!(has(&info_trace, "\" c\\\\+\\\\+\":\"body\\n\""));

    let src = "# Top\n\n[go][dst]\n\n[dst]: /target\n";
    let bytes: &[u8] = bytes_of(&src);
    let expected = stream_events_trace(src, Flavor::Gfm, bytes.len());
    let mut probe = EventStream::new(Flavor::Gfm);
    let mut early_batches: usize = 0;
    probe.feed(b"# Top\n\n", |_, _| early_batches += 1);
    assert!(early_batches == 1);
    assert!(probe.deferred_bytes() == 0);
    probe.feed(b"[go][dst]\n\n", |_, _| early_batches += 1);
    assert!(early_batches == 1);
    assert!(probe.deferred_bytes() > 0);

    for cut in 0..=bytes.len() {
        let mut stream = EventStream::new(Flavor::Gfm);
        let mut out = Vec::<u8>::with_capacity(256);
        stream.feed(&bytes[0..cut], |batch, inlines| {
            push_batch_trace(&mut out, inlines, &batch)
        });
        let before = out.len();
        let point = stream.begin_index();
        stream.feed(&bytes[cut..bytes.len()], |batch, inlines| {
            push_batch_trace(&mut out, inlines, &batch)
        });
        assert!(out.len() == before);
        stream.rewind(point);
        stream.feed(&bytes[cut..bytes.len()], |batch, inlines| {
            push_batch_trace(&mut out, inlines, &batch)
        });
        stream.finish(|batch, inlines| push_batch_trace(&mut out, inlines, &batch));
        let got = out.to_str_lossy();
        assert_clean_trace(&format!("event-bm-{}", cut), &got);
        assert!(got == expected)
    }

    let mut empty_stream = EventStream::new(Flavor::Gfm);
    let mut empty_out = Vec::<u8>::new();
    let empty_chunks: [&[u8]; 4] = [b"", b"line1\r", b"", b"\n\n#\n"];
    for chunk in empty_chunks {
        empty_stream.feed(chunk, |batch, inlines| {
            push_batch_trace(&mut empty_out, inlines, &batch)
        })
    }
    empty_stream.finish(|batch, inlines| push_batch_trace(&mut empty_out, inlines, &batch));
    let empty_trace = empty_out.to_str_lossy();
    assert!(empty_trace == stream_events_trace("line1\r\n\n#\n", Flavor::Gfm, 1));
    assert!(has(&empty_trace, "H1[0..0]=\"\""))
}

/// deferred_bytes counts partial lines and stored reference definitions
#[test]
fn deferred_bytes_counts_partial_lines_and_stored_reference_definitions() {
    let long_url = repeat("u", 2000);
    let long_key = repeat("k", 300);
    let def_block = format!("[{}]: /{}\n\n", long_key, long_url);
    let partial_chunk = repeat("x", 1500);

    let mut renderer = Renderer::html(Options::gfm());
    let mut out = Out::new(64);
    renderer.feed(&def_block, &mut out);
    assert!(renderer.deferred_bytes() == 0);
    renderer.feed("[later]\n\n", &mut out);
    let after_ref = renderer.deferred_bytes();
    assert!(after_ref >= 2300);
    renderer.feed(&partial_chunk, &mut out);
    assert!(renderer.deferred_bytes() == after_ref + 1500);

    let mut stream = EventStream::new(Flavor::Gfm);
    stream.feed(&def_block, |_, _| {});
    assert!(stream.deferred_bytes() == 0);
    stream.feed("[later]\n\n", |_, _| {});
    let stream_base = stream.deferred_bytes();
    assert!(stream_base >= 2300);
    stream.feed(&partial_chunk, |_, _| {});
    assert!(stream.deferred_bytes() == stream_base + 1500)
}

/// Batch source offsets match original bytes across line endings, BOM, prefixes, tabs, NUL, and EOF
#[test]
fn batch_source_offsets_match_original_bytes_across_line_endings_bom_prefixes_tabs_nul_and_eof() {
    let lf = "hello\nworld\n\n# Head\n\n---\n\n<div>ok</div>\n\n#\n";
    let lf_bytes: &[u8] = bytes_of(&lf);
    let mut lf_hits: Vec<&str> = vec![];
    parse_events(lf, Flavor::Gfm, |batch, _| {
        assert!(batch.sources.len() == batch.events.len());
        for i in 0..batch.events.len() {
            let span = batch.sources[i].clone();
            match &batch.events[i] {
                Block::Para { text, .. } => {
                    assert!(batch.run_count() == 1);
                    assert!(batch.source_span(text.clone()) == *text);
                    assert_src_slice(lf_bytes, span.clone(), "hello\nworld");
                    assert_src_slice(
                        lf_bytes,
                        batch.source_span(Span { start: 6, end: 11 }),
                        "world",
                    );
                    lf_hits.push("P")
                }
                Block::Heading { text, .. } => {
                    if text.is_empty() {
                        assert!(batch.run_count() == 0);
                        assert_src_slice(lf_bytes, span.clone(), "#");
                        assert!(
                            batch.source_span(text.clone())
                                == Span {
                                    start: span.start,
                                    end: span.start
                                }
                        );
                        lf_hits.push("HE")
                    } else {
                        assert!(batch.run_count() == 1);
                        assert_src_slice(lf_bytes, span.clone(), "# Head");
                        assert_src_slice(lf_bytes, batch.source_span(text.clone()), "Head");
                        lf_hits.push("H")
                    }
                }
                Block::Rule => {
                    assert!(batch.run_count() == 0);
                    assert_src_slice(lf_bytes, span.clone(), "---");
                    assert!(batch.text.is_empty());
                    assert!(
                        batch.source_span(Span { start: 0, end: 0 })
                            == Span {
                                start: span.start,
                                end: span.start
                            }
                    );
                    lf_hits.push("R")
                }
                Block::Raw(text) => {
                    assert!(batch.run_count() == 1);
                    assert_src_slice(lf_bytes, span.clone(), "<div>ok</div>");
                    assert_src_slice(lf_bytes, batch.source_span(text.clone()), "<div>ok</div>\n");
                    lf_hits.push("X")
                }
                _ => fail_msg("unexpected LF block event"),
            }
        }
    });
    assert!(lf_hits.len() == 5);

    let mut buf = Vec::<u8>::new();
    buf.push_str("\u{feff}# Title 日本\r\n\r\n");
    buf.push_str("[ref]: /u\r\nSub\r\n---\r\n\r\n");
    buf.push_str("> first\x00a\r\n> second 🌿  \r\n\r\n");
    buf.push_str("```rust\r\nlet x = 1\r\n```\r\n\r\n");
    buf.push_str("  ```rs\r\n\tx\r\n  ```\r\n\r\n");
    buf.push_str("    ind1\r\n\r\n    ind2\r\n    \r\n");
    buf.push_str("intro\r\n  | A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n\r\n");
    buf.push_str("- [x] done\r\n\r\n- next\r\n\r\n");
    buf.push_str("~~~md\r\nunclosed");
    let doc = buf.to_str_lossy();
    let doc_bytes: &[u8] = bytes_of(&doc);

    let mut saw: Vec<&str> = vec![];
    parse_events(&doc, Flavor::Gfm, |batch, _| {
        assert!(batch.sources.len() == batch.events.len());
        for i in 0..batch.events.len() {
            let span = batch.sources[i].clone();
            match &batch.events[i] {
                Block::Heading { level: 1, text } => {
                    assert_src_slice(doc_bytes, span.clone(), "# Title 日本");
                    assert_src_slice(doc_bytes, batch.source_span(text.clone()), "Title 日本");
                    saw.push("H1")
                }
                Block::Heading { level: 2, text } => {
                    assert_src_slice(doc_bytes, span.clone(), "Sub\r\n---");
                    assert_src_slice(doc_bytes, batch.source_span(text.clone()), "Sub");
                    saw.push("H2")
                }
                Block::Heading { .. } => fail_msg("unexpected heading level"),
                Block::Quote(1) => {
                    assert_src_slice(doc_bytes, span.clone(), "> first\x00a\r\n> second 🌿  ");
                    saw.push("Q")
                }
                Block::EndQuote(1) => {
                    assert!(span.is_empty());
                    saw.push("/Q")
                }
                Block::Para { text, parent } => {
                    let mapped = batch.source_span(text.clone());
                    if parent.is_none() {
                        if !saw.is_empty() && saw[saw.len() - 1] == "Q" {
                            assert_src_slice(doc_bytes, span.clone(), "first\x00a\r\n> second 🌿");
                            assert_src_slice(
                                doc_bytes,
                                mapped.clone(),
                                "first\x00a\r\n> second 🌿",
                            );
                            assert_src_slice(
                                doc_bytes,
                                batch.source_span(Span {
                                    start: text.start,
                                    end: text.start + 7,
                                }),
                                "first\x00a",
                            );
                            assert_src_slice(
                                doc_bytes,
                                batch.source_span(Span {
                                    start: text.start + 7,
                                    end: text.start + 8,
                                }),
                                "\r\n",
                            );
                            assert_src_slice(
                                doc_bytes,
                                batch.source_span(Span {
                                    start: text.start + 8,
                                    end: text.end,
                                }),
                                "second 🌿",
                            );
                            saw.push("PQ")
                        } else {
                            assert_src_slice(doc_bytes, span.clone(), "intro");
                            assert_src_slice(doc_bytes, mapped.clone(), "intro");
                            saw.push("PI")
                        }
                    } else if saw[saw.len() - 1] == "LI1" {
                        assert_src_slice(doc_bytes, span.clone(), "done");
                        assert_src_slice(doc_bytes, mapped.clone(), "done");
                        saw.push("PL1")
                    } else {
                        assert_src_slice(doc_bytes, span.clone(), "next");
                        assert_src_slice(doc_bytes, mapped.clone(), "next");
                        saw.push("PL2")
                    }
                }
                Block::Code { info, text } => {
                    let info_span = batch.source_span(info.clone());
                    let text_span = batch.source_span(text.clone());
                    let info_bytes = info.slice(batch.text);
                    if info_bytes.len() == 4 {
                        assert_src_slice(doc_bytes, span.clone(), "```rust\r\nlet x = 1\r\n```");
                        assert_src_slice(doc_bytes, info_span.clone(), "rust");
                        assert_src_slice(doc_bytes, text_span.clone(), "let x = 1\r\n");
                        saw.push("C1")
                    } else if info_bytes.len() == 2 && info_bytes[0] == b'r' {
                        // Partial tab expansion: both spare spaces map back to the single tab byte.
                        assert_src_slice(doc_bytes, span.clone(), "```rs\r\n\tx\r\n  ```");
                        assert_src_slice(doc_bytes, info_span.clone(), "rs");
                        assert_src_slice(doc_bytes, text_span.clone(), "\tx\r\n");
                        assert_src_slice(
                            doc_bytes,
                            batch.source_span(Span {
                                start: text.start,
                                end: text.start + 1,
                            }),
                            "\t",
                        );
                        assert_src_slice(
                            doc_bytes,
                            batch.source_span(Span {
                                start: text.start + 1,
                                end: text.start + 2,
                            }),
                            "\t",
                        );
                        assert_src_slice(
                            doc_bytes,
                            batch.source_span(Span {
                                start: text.start + 2,
                                end: text.start + 3,
                            }),
                            "x",
                        );
                        saw.push("C2")
                    } else if info.is_empty() {
                        assert_src_slice(doc_bytes, span.clone(), "    ind1\r\n\r\n    ind2");
                        assert_src_slice(doc_bytes, text_span.clone(), "ind1\r\n\r\n    ind2\r\n");
                        saw.push("C3")
                    } else {
                        // Unterminated EOF: synthetic newline maps to zero bytes at doc end.
                        assert_src_slice(doc_bytes, span.clone(), "~~~md\r\nunclosed");
                        assert_src_slice(doc_bytes, info_span.clone(), "md");
                        assert_src_slice(doc_bytes, text_span.clone(), "unclosed");
                        assert!(text_span.end == doc_bytes.len());
                        saw.push("C4")
                    }
                }
                Block::Table { text, columns, .. } => {
                    assert_src_slice(
                        doc_bytes,
                        span.clone(),
                        "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |",
                    );
                    assert_src_slice(
                        doc_bytes,
                        batch.source_span(text.clone()),
                        "| A | B |\r\n  | - | - |\r\n  | 1 | 2 |\r\n",
                    );
                    let first_col = batch.columns[columns.start].cell.clone();
                    let second_col = batch.columns[columns.start + 1].cell.clone();
                    assert_src_slice(
                        doc_bytes,
                        batch.source_span(Span {
                            start: text.start + first_col.start,
                            end: text.start + first_col.end,
                        }),
                        "A",
                    );
                    assert_src_slice(
                        doc_bytes,
                        batch.source_span(Span {
                            start: text.start + second_col.start,
                            end: text.start + second_col.end,
                        }),
                        "B",
                    );
                    saw.push("T")
                }
                Block::Item {
                    task: Task::Checked,
                    ..
                } => {
                    assert_src_slice(doc_bytes, span.clone(), "- [x] done");
                    saw.push("LI1")
                }
                Block::Item { .. } => {
                    assert_src_slice(doc_bytes, span.clone(), "- next");
                    saw.push("LI2")
                }
                Block::EndItem => {
                    assert!(span.is_empty());
                    saw.push("/LI")
                }
                Block::EndList { count: 1, .. } => {
                    assert!(span.is_empty());
                    saw.push("/L")
                }
                _ => fail_msg("unexpected CRLF block event"),
            }
        }
    });
    assert!(saw.len() == 17);

    let mixed =
        "[r]: /u\r\nSub\r===\r\r```a\rhi\r```\r\n> > a\r\n> b\r\n\r\n> - x\r\n>\r\n> - y\r\n";
    let mixed_bytes: &[u8] = bytes_of(&mixed);
    let mut mixed_hits: usize = 0;
    parse_events(mixed, Flavor::Gfm, |batch, _| {
        assert!(batch.sources.len() == batch.events.len());
        for i in 0..batch.events.len() {
            let span = batch.sources[i].clone();
            match &batch.events[i] {
                Block::Heading { text, .. } => {
                    assert_src_slice(mixed_bytes, span.clone(), "Sub\r===");
                    assert_src_slice(mixed_bytes, batch.source_span(text.clone()), "Sub");
                    mixed_hits += 1
                }
                Block::Code { info, text } => {
                    assert_src_slice(mixed_bytes, span.clone(), "```a\rhi\r```");
                    assert_src_slice(mixed_bytes, batch.source_span(info.clone()), "a");
                    assert_src_slice(mixed_bytes, batch.source_span(text.clone()), "hi\r");
                    mixed_hits += 1
                }
                Block::Quote(2) => {
                    assert_src_slice(mixed_bytes, span.clone(), "> > a\r\n> b");
                    mixed_hits += 1
                }
                Block::Quote(1) => {
                    assert_src_slice(mixed_bytes, span.clone(), "> - x\r\n>\r\n> - y");
                    mixed_hits += 1
                }
                Block::Item {
                    position: Position::First { .. },
                    ..
                } => {
                    assert_src_slice(mixed_bytes, span.clone(), "- x");
                    mixed_hits += 1
                }
                Block::Item {
                    position: Position::Next,
                    ..
                } => {
                    assert_src_slice(mixed_bytes, span.clone(), "- y");
                    mixed_hits += 1
                }
                _ => (),
            }
        }
    });
    assert!(mixed_hits == 6);

    let tab_doc = ">\t<!--x-->\n>\n>\t  a\n";
    let tab_bytes: &[u8] = bytes_of(&tab_doc);
    let mut tab_hits: usize = 0;
    parse_events(tab_doc, Flavor::Gfm, |batch, _| {
        for i in 0..batch.events.len() {
            let span = batch.sources[i].clone();
            match &batch.events[i] {
                Block::Raw(text) => {
                    let text_span = batch.source_span(text.clone());
                    assert!(span.start <= text_span.start);
                    assert_src_slice(tab_bytes, span.clone(), "\t<!--x-->");
                    assert_src_slice(tab_bytes, text_span.clone(), "\t<!--x-->\n");
                    tab_hits += 1
                }
                Block::Code { text, .. } => {
                    let text_span = batch.source_span(text.clone());
                    assert!(span.start <= text_span.start);
                    assert_src_slice(tab_bytes, span.clone(), "\t  a");
                    assert_src_slice(tab_bytes, text_span.clone(), "a\n");
                    tab_hits += 1
                }
                _ => (),
            }
        }
    });
    assert!(tab_hits == 2);

    for i in 0..MARKER_ONLY_QUOTE_TRACES.len() {
        let (input, want) = MARKER_ONLY_QUOTE_TRACES[i];
        let got = source_trace(input, Flavor::Gfm, 1);
        assert_eq_str(format!("quote-marker[{}]", i), &got, want)
    }
}

/// Batch source offsets are chunk-invariant across CRLF splits, bookmarks, and OOB clamping
#[test]
fn batch_source_offsets_are_chunk_invariant_across_crlf_splits_bookmarks_and_oob_clamping() {
    let mut buf = Vec::<u8>::new();
    buf.push_str("\u{feff}# Top\r\n\r\n<!--x-->\r\n\r\n<div>x</div>\r\n\r\n");
    buf.push_str("> > deep\r\n> shallow\r\n\r\n");
    buf.push_str("[go][dst]\r\n\r\n```sh\r\necho 1\r\n```\r\n\r\n");
    buf.push_str("a\r\rb\r\n\r\n[dst]: /ok\r\n");
    buf.push_str("tail no eol");
    let doc = buf.to_str_lossy();
    let raw: &[u8] = bytes_of(&doc);

    let full = source_trace(&doc, Flavor::Gfm, raw.len() + 1);
    for size in [1usize, 2, 3, 5, 7, 13, 32] {
        let got = source_trace(&doc, Flavor::Gfm, size);
        assert!(got == full)
    }

    let bm_doc = "\u{feff}<!--x-->\r\n\r\n[go][r]\r\n\r\n[r]: /t\r\n";
    let bm_bytes: &[u8] = bytes_of(&bm_doc);
    let bm_want = source_trace(bm_doc, Flavor::Gfm, bm_bytes.len());
    for cut in 0..=bm_bytes.len() {
        let mut stream = EventStream::new(Flavor::Gfm);
        let mut out = Vec::<u8>::new();
        let mut leaked: usize = 0;
        stream.feed(&bm_bytes[0..cut], |batch, _| {
            push_source_batch_trace(&mut out, &batch, bm_bytes)
        });
        let point = stream.begin_index();
        stream.feed(&bm_bytes[cut..bm_bytes.len()], |_, _| leaked += 1);
        assert!(leaked == 0);
        stream.rewind(point);
        stream.feed(&bm_bytes[cut..bm_bytes.len()], |batch, _| {
            push_source_batch_trace(&mut out, &batch, bm_bytes)
        });
        stream.finish(|batch, _| push_source_batch_trace(&mut out, &batch, bm_bytes));
        assert_eq_str(format!("src-bm-{}", cut), out.to_str_lossy(), &bm_want)
    }

    assert!(source_trace("", Flavor::Gfm, 1).is_empty());
    assert!(source_trace("   \r\n\r\n", Flavor::Gfm, 1).is_empty());

    // Type 2 HTML comment closes on the same line, flushing once CR vs CRLF resolves.
    let mut split_stream = EventStream::new(Flavor::Gfm);
    let mut seen_raw: usize = 0;
    split_stream.feed(b"<!--x-->\r", |_, _| seen_raw += 1);
    assert!(seen_raw == 0);
    split_stream.feed(b"", |_, _| seen_raw += 1);
    assert!(seen_raw == 0);
    split_stream.feed(b"\n", |batch, _| {
        if let Block::Raw(text) = &batch.events[0] {
            assert!(batch.source_span(text.clone()) == Span { start: 0, end: 10 });
            assert!(batch.sources[0].clone() == Span { start: 0, end: 8 });
            seen_raw += 1
        }
    });
    assert!(seen_raw == 1);
    split_stream.finish(|_, _| seen_raw += 1);
    assert!(seen_raw == 1);

    let mut bare_stream = EventStream::new(Flavor::Gfm);
    let mut seen_bare: usize = 0;
    bare_stream.feed(b"<!--x-->\r", |_, _| seen_bare += 1);
    assert!(seen_bare == 0);
    bare_stream.finish(|batch, _| {
        if let Block::Raw(text) = &batch.events[0] {
            assert!(batch.source_span(text.clone()) == Span { start: 0, end: 9 });
            assert!(batch.sources[0].clone() == Span { start: 0, end: 8 });
            seen_bare += 1
        }
    });
    assert!(seen_bare == 1);

    parse_events("ab\r\ncd", Flavor::Gfm, |batch, _| {
        let len = batch.text.len();
        assert!(batch.source_span(Span { start: 0, end: 999 }) == Span { start: 0, end: 6 });
        assert!(
            batch.source_span(Span {
                start: 999,
                end: 1200
            }) == Span { start: 6, end: 6 }
        );
        assert!(batch.source_span(Span { start: 4, end: 1 }) == Span { start: 5, end: 5 });
        assert!(batch.source_span(Span { start: 99, end: 2 }) == Span { start: 6, end: 6 });
        let mut prev = 0;
        for k in 0..=len {
            let empty = batch.source_span(Span { start: k, end: k });
            assert!(empty.start == empty.end);
            assert!(empty.start >= prev);
            assert!(empty.end <= 6);
            prev = empty.start
        }
    })
}

/// EventStream.reset and Renderer.reset isolate state, restore flavor, and reuse capacity
#[test]
fn eventstream_reset_and_renderer_reset_isolate_state_restore_flavor_and_reuse_capacity() {
    let mut reused = EventStream::new(Flavor::Gfm);
    reused.reset();
    reused.reset();
    for chunk in [1usize, 3, 4096] {
        for src in RESET_DOCS {
            let got = trace_reused_stream(&mut reused, src, chunk);
            let want = stream_events_trace(src, Flavor::Gfm, chunk);
            assert_clean_trace(&format!("reset-{}", chunk), &got);
            assert!(got == want);
            reused.reset();
            assert!(reused.deferred_bytes() == 0)
        }
    }

    reused.feed(b"```rust\nlet unfinished = 1\r", |_, _| {});
    reused.reset();
    assert!(
        trace_reused_stream(&mut reused, "\n# AfterCR\n", 1)
            == stream_events_trace("\n# AfterCR\n", Flavor::Gfm, 1)
    );

    reused.reset();
    reused.feed(b"[pending][later]\n\nparagraph", |_, _| {});
    assert!(reused.deferred_bytes() > 0);
    reused.reset();
    assert!(reused.deferred_bytes() == 0);
    let mut immediate: usize = 0;
    reused.feed(b"Hello\n\n", |_, _| immediate += 1);
    assert!(immediate == 1);

    reused.reset();
    let mut _abandoned = reused.begin_index();
    reused.feed(b"[secret]: https://leak.test\n", |_, _| {});
    reused.reset();
    assert!(
        trace_reused_stream(&mut reused, "[secret]\n", 64)
            == stream_events_trace("[secret]\n", Flavor::Gfm, 64)
    );

    // Warmed EventStream parses a second identical document without touching the heap.
    let sample = "# Heading\n\n- one *a* **b**\n- two `code`\n\n```rust\nlet x = 1\n```\n";
    reused.reset();
    reused.feed(sample, |batch, inlines| {
        for event in batch.events {
            match event {
                Block::Para { text, .. } | Block::Heading { text, .. } => {
                    inlines.parse(text.slice(batch.text), |_| {})
                }
                _ => (),
            }
        }
    });
    reused.finish(|_, _| {});
    reused.reset();
    let allocs_before = heap_allocs();
    let mut seen: usize = 0;
    reused.feed(sample, |batch, inlines| {
        for event in batch.events {
            seen += 1;
            match event {
                Block::Para { text, .. } | Block::Heading { text, .. } => {
                    inlines.parse(text.slice(batch.text), |_| seen += 1)
                }
                _ => (),
            }
        }
    });
    reused.finish(|batch, _| seen += batch.events.len());
    let allocs_after = heap_allocs();
    assert!(seen > 0);
    assert!(allocs_after == allocs_before);

    let mut html_renderer = Renderer::html(Options::plain());
    let mut first_out = Out::new(64);
    html_renderer.feed("# Same\n\n# Same\n", &mut first_out);
    html_renderer.finish_into(&mut first_out);
    let first_html = first_out.finish();
    html_renderer.reset();
    let mut second_out = Out::new(64);
    html_renderer.feed("# Same\n\n# Same\n", &mut second_out);
    html_renderer.finish_into(&mut second_out);
    assert_eq_str("reset-slugs", second_out.finish(), &first_html);

    let mut ansi_renderer = Renderer::ansi(40, Flavor::Gfm);
    let mut ansi_first = Out::new(64);
    ansi_renderer.feed("\x1b[31", &mut ansi_first);
    ansi_renderer.reset();
    let mut ansi_second = Out::new(64);
    ansi_renderer.feed("clean **text**\n", &mut ansi_second);
    ansi_renderer.finish_into(&mut ansi_second);
    assert_eq_str(
        "reset-ansi",
        ansi_second.finish(),
        to_ansi("clean **text**\n", 40),
    );

    let mut cm_renderer = Renderer::html(Options {
        flavor: Flavor::CommonMark,
        ..Options::plain()
    });
    let cm_bookmark = begin_index(&mut cm_renderer);
    let mut gfm_renderer = Renderer::html(Options {
        flavor: Flavor::Gfm,
        ..Options::plain()
    });
    rewind(&mut gfm_renderer, cm_bookmark);
    gfm_renderer.reset();
    let mut table_out = Out::new(64);
    gfm_renderer.feed(b"| A | B |\n| - | - |\n| 1 | 2 |\n", &mut table_out);
    gfm_renderer.finish_into(&mut table_out);
    assert!(table_out.finish().contains("<table>"));

    let mut big = Vec::<u8>::with_capacity(8192);
    for i in 0..400 {
        big.push_str(format!("# Heading {}\n[r{}]: https://e.test/{}\n", i, i, i))
    }
    big.push_str("\n[r0] [r399]\n");
    let mut big_out = Out::new(256);
    gfm_renderer.reset();
    gfm_renderer.feed(big.view_of(), &mut big_out);
    gfm_renderer.finish_into(&mut big_out);
    assert!(gfm_renderer.0.map_capacities().0 > 256);
    assert!(gfm_renderer.0.map_capacities().1 > 256);
    gfm_renderer.reset();
    assert!(gfm_renderer.0.map_capacities().0 == 0);
    assert!(gfm_renderer.0.map_capacities().1 == 0);
    let mut after_out = Out::new(64);
    gfm_renderer.feed(b"[r0] [r399]\n", &mut after_out);
    gfm_renderer.finish_into(&mut after_out);
    let after_html = after_out.finish();
    assert!(!after_html.contains("https://e.test/"));
    assert!(after_html.contains("[r0]"))
}

/// empty list item followed by multiple blank lines keeps one list and controls
#[test]
fn empty_list_item_followed_by_multiple_blank_lines_keeps_one_list_and_controls() {
    let cm = Options::commonmark();
    let ul_loose = "<ul>\n<li></li>\n<li>\n<p>a</p>\n</li>\n</ul>\n";
    for i in 0..EMPTY_LIST_LOOSE_INPUTS.len() {
        assert_eq_str(
            format!("empty-loose[{}]", i),
            to_html_with(EMPTY_LIST_LOOSE_INPUTS[i], cm),
            ul_loose,
        )
    }

    let nested_inner_loose = "<ul>\n<li>a\n<ul>\n<li>\n<p>b</p>\n</li>\n<li></li>\n<li>\n<p>c</p>\n</li>\n</ul>\n</li>\n</ul>\n";
    for i in 0..EMPTY_LIST_NESTED_INNER_INPUTS.len() {
        assert_eq_str(
            format!("empty-nested[{}]", i),
            to_html_with(EMPTY_LIST_NESTED_INNER_INPUTS[i], cm),
            nested_inner_loose,
        )
    }

    let close_foo = "<ul>\n<li></li>\n</ul>\n<p>foo</p>\n";
    for i in 0..EMPTY_LIST_CLOSE_FOO_INPUTS.len() {
        assert_eq_str(
            format!("empty-close[{}]", i),
            to_html_with(EMPTY_LIST_CLOSE_FOO_INPUTS[i], cm),
            close_foo,
        )
    }

    for i in 0..EMPTY_LIST_CM_CASES.len() {
        let (input, want) = EMPTY_LIST_CM_CASES[i];
        assert_eq_str(format!("empty-cm[{}]", i), to_html_with(input, cm), want)
    }

    assert_eq_str(
        "empty-doc-flavor",
        to_html("-\n\n\n- a\n"),
        "<ul>\n<li></li>\n<li><p>a</p>\n</li>\n</ul>\n",
    );
    assert_eq_str(
        "empty-gfm-flavor",
        to_html_with("-\n\n\n- a\n", Options::gfm()),
        ul_loose,
    );

    // Streaming split across the blank lines keeps the empty item's single-byte span.
    let mut stream = HtmlStream::new(cm);
    let mut streamed = Vec::<u8>::new();
    streamed.push_str(stream.render("-\n\n"));
    streamed.push_str(stream.render("\n"));
    streamed.push_str(stream.render("- a\n"));
    streamed.push_str(stream.finish());
    assert_eq_str("empty-streamed", &streamed, ul_loose);
    assert_eq_str(
        "empty-source",
        source_trace("-\n\n\n- a\n", Flavor::CommonMark, 1),
        "B{0@0..1:LI;1@1..1:/LI;2@4..7:LI;3@6..7:P[6..7];4@7..7:/L(1);}",
    )
}

/// hot-path scanners and predicates stay within zero-allocation budget
#[test]
fn hot_path_scanners_and_predicates_stay_within_zero_allocation_budget() {
    assert!(budget_safe_url_bytes(b"https://example.test/a?b=1"));
    assert!(budget_safe_url_bytes(b"../relative/path"));
    assert!(!budget_safe_url_bytes(b" \tjava\x7fscript:alert(1)"));

    let long_plain = repeat("a", 80);
    let long_escaped = format!("{}'tail", long_plain);
    assert!(budget_html_special_at(bytes_of(&long_plain), 0, long_plain.len()) == 80);
    assert!(budget_html_special_at(bytes_of(&long_escaped), 0, long_escaped.len()) == 80);
    assert!(budget_html_special_at(b"ab&cd", 0, 5) == 2);

    assert!(budget_is_plain_para_gfm(bytes_of(&long_plain)));
    assert!(!budget_is_plain_para_gfm(b"see www.example.test"));
    assert!(!budget_is_plain_para_gfm(b"a:b"));

    let (amp_next, amp_packed) = budget_entity_lookup(b"x&amp;y", 1);
    assert!(amp_next == 6);
    assert!(amp_packed == [0x26]);
    let (copy_next, copy_packed) = budget_entity_lookup(b"&copy;", 0);
    assert!(copy_next == 6);
    assert!(copy_packed == [0xc2, 0xa9]);
    let (num_next, num_packed) = budget_entity_lookup(b"&#x1F33F;", 0);
    assert!(num_next == 9);
    assert!(num_packed == [0xf0, 0x9f, 0x8c, 0xbf]);
    let (miss_next, miss_packed) = budget_entity_lookup(b"&nope;", 0);
    assert!(miss_next == 0);
    assert!(miss_packed.is_empty());

    assert!(budget_flank_byte(b"a* ", 0) == b'a');
    assert!(budget_flank_byte(b"a* ", 1) == b'*');
    assert!(budget_flank_byte(bytes_of(&"é"), 1) == b'a');
    assert!(budget_flank_byte(bytes_of(&"\u{00a0}"), 0) == b' ');
    assert!(budget_flank_byte(bytes_of(&"«"), 1) == b'!');
    assert!(budget_flank_byte(bytes_of(&"日"), 2) == b'a');
    assert!(budget_flank_byte(bytes_of(&"。"), 0) == b'!');
    assert!(budget_flank_byte(bytes_of(&"×"), 0) == b'!');

    assert!(budget_is_angle_autolink(b"https://example.test/x"));
    assert!(budget_is_angle_autolink(b"user@example.test"));
    assert!(!budget_is_angle_autolink(b"a@-b.test"));

    assert!(budget_gfm_disallowed_tag(b"<SCRIPT src=x>"));
    assert!(budget_gfm_disallowed_tag(b"</textarea>"));
    assert!(!budget_gfm_disallowed_tag(b"<scriptx>"));
    assert!(!budget_gfm_disallowed_tag(b"<div>"));

    let first_tab = budget_indent(b"\tx", Column::default(), 2);
    assert!(first_tab.at == 1);
    assert!(first_tab.col == 2);
    assert!(first_tab.spare == 2);
    let rest_tab = budget_indent(b"\tx", first_tab, 4);
    assert!(rest_tab.at == 1);
    assert!(rest_tab.col == 4);
    assert!(rest_tab.spare == 0);

    let mut ruled_out = 0;
    assert!(budget_thematic(b"- - -  ", 0, &mut ruled_out));
    assert!(ruled_out == 0);
    assert!(!budget_thematic(b"- - x", 0, &mut ruled_out));
    assert!(ruled_out == 4);
    assert!(!budget_thematic(b"- - x", 2, &mut ruled_out));
    assert!(ruled_out == 4);

    assert!(budget_ans_width("\x1b[38;5;196m日本\x1b[0m!") == 5);
    assert!(budget_ans_width("\x1b]8;;https://example.test\x07ok\x1b]8;;\x07") == 2)
}

// Seeded property tests
/// seeded HTML and XHTML escaping and SIMD scanners match scalar oracle
#[test]
fn seeded_html_and_xhtml_escaping_and_simd_scanners_match_scalar_oracle() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            let len = draw_length(&mut t);
            let data = draw_escape_input(&mut t, len);
            let bytes = data.view_of();
            let from: usize = if bytes.is_empty() {
                0
            } else {
                t.uint_span(0, bytes.len())
            };
            let to = t.uint_span(from, bytes.len() + 4);

            assert!(
                html_special_at(bytes, from, to)
                    == ref_escape_pos(bytes, from, to, EscapeKind::Html)
            );
            assert!(
                xhtml_special_at(bytes, from, to)
                    == ref_escape_pos(bytes, from, to, EscapeKind::Xhtml)
            );
            assert!(is_plain_para_gfm(bytes) == ref_is_plain_para_gfm(bytes));

            let mut html_out = Out::new(bytes.len());
            rh_escape_html(&mut html_out, bytes);
            assert_eq_str(
                format!("esc-html-{}", trial),
                html_out.finish(),
                ref_escape_html(bytes, EscapeKind::Html),
            );

            let mut xhtml_out = Out::new(bytes.len());
            rh_escape_xhtml(&mut xhtml_out, bytes);
            assert_eq_str(
                format!("esc-xhtml-{}", trial),
                xhtml_out.finish(),
                ref_escape_html(bytes, EscapeKind::Xhtml),
            )
        }
    }
}

/// seeded numeric and named character references match CommonMark 2.5 oracle
#[test]
fn seeded_numeric_and_named_character_references_match_commonmark_2_5_oracle() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            for step in 0..6 {
                let shape = ENTITY_SHAPES[t.pick(ENTITY_SHAPES.len())];
                let prefix_len = t.uint_span(0, 5);
                let mut buf = Vec::<u8>::with_capacity(32);
                buf.push_str(repeat("p", prefix_len));
                let want_decoded: Option<String> = match shape {
                    EntityShape::Decimal => {
                        let digits = t.uint_span(1, 7);
                        let mut value: usize = 0;
                        buf.push_str("&#");
                        for _ in 0..digits {
                            let digit = t.pick(10);
                            buf.push_byte(b'0' + digit.to_u8());
                            value = value * 10 + digit
                        }
                        buf.push_byte(b';');
                        Some(ref_scalar_utf8(value))
                    }
                    EntityShape::HexLower | EntityShape::HexUpper => {
                        let digits = t.uint_span(1, 6);
                        let (hex_text, value) = draw_hex_digits(&mut t, digits, shape);
                        buf.push_str(if matches!(shape, EntityShape::HexUpper) {
                            "&#X"
                        } else {
                            "&#x"
                        });
                        buf.push_str(&hex_text);
                        buf.push_byte(b';');
                        Some(ref_scalar_utf8(value))
                    }
                    EntityShape::Named => {
                        let (entity, decoded) =
                            NAMED_ENTITY_ORACLE[t.pick(NAMED_ENTITY_ORACLE.len())];
                        buf.push_str(entity);
                        Some(decoded.to_string())
                    }
                    EntityShape::Invalid => {
                        buf.push_str(INVALID_ENTITIES[t.pick(INVALID_ENTITIES.len())]);
                        None
                    }
                };
                let expected_end = buf.len();
                buf.push_str("tail");
                let (next, packed) = entity_lookup(buf.view_of(), prefix_len);
                match want_decoded {
                    Some(want) => {
                        assert_msg(
                            next == expected_end,
                            format!(
                                "entity {}.{}: next={}, want {}",
                                trial, step, next, expected_end
                            ),
                        );
                        assert_eq_str(format!("entity-{}.{}", trial, step), &packed, &want)
                    }
                    None => {
                        assert!(next == 0);
                        assert!(packed.is_empty())
                    }
                }
            }
        }
    }
}

/// seeded URL allowlist and angle autolinks match scheme-allowlist and CommonMark 6.5 oracles
#[test]
fn seeded_url_allowlist_and_angle_autolinks_match_scheme_allowlist_and_commonmark_6_5_oracles() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            for step in 0..6 {
                let url = draw_url_candidate(&mut t);
                let url_bytes = url.view_of();
                let got_safe = safe_url_bytes(url_bytes);
                let want_safe = ref_safe_url(url_bytes);
                assert_msg(
                    got_safe == want_safe,
                    format!(
                        "url {}.{}: got {}, want {}",
                        trial, step, got_safe, want_safe
                    ),
                );

                let auto = draw_autolink_candidate(&mut t);
                let auto_bytes = auto.view_of();
                let got_auto = is_angle_autolink(auto_bytes);
                let want_auto = ref_is_angle_autolink(auto_bytes);
                assert_msg(
                    got_auto == want_auto,
                    format!(
                        "autolink {}.{}: got {}, want {}",
                        trial, step, got_auto, want_auto
                    ),
                )
            }
        }
    }
}

/// seeded streaming HtmlStream and EventStream match whole-input across random chunk splits
#[test]
fn seeded_streaming_htmlstream_and_eventstream_match_whole_input_across_random_chunk_splits() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        let mut reused = EventStream::new(Flavor::Gfm);
        for trial in 0..8 {
            let block_count = t.uint_span(1, 7);
            let lf_doc = draw_markdown_doc(&mut t, block_count);
            let doc = draw_mixed_endings(&mut t, &lf_doc);
            let bytes: &[u8] = bytes_of(&doc);
            let flavor = FLAVORS[t.pick(FLAVORS.len())];
            let options = options_for_flavor(flavor);
            let want_html = to_html_with(&doc, options);

            let mut renderer = Renderer::html(options);
            let mut html_out = Out::new(doc.len() * 2 + 64);
            let mut at = 0;
            while at < bytes.len() {
                if t.pick(8) == 0 {
                    renderer.feed(&bytes[at..at], &mut html_out)
                }
                let end = at + draw_chunk_take(&mut t, bytes.len() - at, 19);
                renderer.feed(&bytes[at..end], &mut html_out);
                at = end
            }
            renderer.finish_into(&mut html_out);
            assert_eq_str(
                format!("stream-html-{}", trial),
                html_out.finish(),
                &want_html,
            );

            let mut hs = HtmlStream::new(options);
            let mut hs_out = Vec::<u8>::with_capacity(doc.len() * 2 + 64);
            let mut pos = 0;
            while pos < doc.len() {
                let first_end = next_utf8_boundary(&doc, pos + 1);
                let end = if first_end >= doc.len() {
                    doc.len()
                } else {
                    next_utf8_boundary(&doc, pos + draw_chunk_take(&mut t, doc.len() - pos, 13))
                };
                hs_out.push_str(hs.render(&doc[pos..end]));
                pos = end
            }
            hs_out.push_str(hs.finish());
            assert_eq_str(
                format!("htmlstream-{}", trial),
                hs_out.to_str_lossy(),
                &want_html,
            );

            let mut one_shot = Vec::<u8>::with_capacity(doc.len() * 4 + 128);
            parse_events(&doc, flavor, |batch, inlines| {
                push_batch_trace(&mut one_shot, inlines, &batch)
            });
            let want_events = one_shot.to_str_lossy();
            assert_clean_trace(&format!("ev-want-{}", trial), &want_events);

            let mut ev_stream = EventStream::new(flavor);
            let mut ev_out = Vec::<u8>::with_capacity(doc.len() * 4 + 128);
            let mut src_stream = EventStream::new(flavor);
            let mut src_out = Vec::<u8>::with_capacity(doc.len() * 4 + 128);
            let mut cursor = 0;
            while cursor < bytes.len() {
                if t.pick(8) == 0 {
                    ev_stream.feed(&bytes[cursor..cursor], |batch, inlines| {
                        push_batch_trace(&mut ev_out, inlines, &batch)
                    });
                    src_stream.feed(&bytes[cursor..cursor], |batch, _| {
                        push_source_batch_trace(&mut src_out, &batch, bytes)
                    })
                }
                let end = cursor + draw_chunk_take(&mut t, bytes.len() - cursor, 17);
                ev_stream.feed(&bytes[cursor..end], |batch, inlines| {
                    push_batch_trace(&mut ev_out, inlines, &batch)
                });
                src_stream.feed(&bytes[cursor..end], |batch, _| {
                    push_source_batch_trace(&mut src_out, &batch, bytes)
                });
                cursor = end
            }
            ev_stream.finish(|batch, inlines| push_batch_trace(&mut ev_out, inlines, &batch));
            src_stream.finish(|batch, _| push_source_batch_trace(&mut src_out, &batch, bytes));
            let got_events = ev_out.to_str_lossy();
            let got_src = src_out.to_str_lossy();
            assert_clean_trace(&format!("ev-got-{}", trial), &got_events);
            assert_clean_trace(&format!("src-got-{}", trial), &got_src);
            assert!(got_events == want_events);
            assert!(got_src == source_trace(&doc, flavor, bytes.len() + 1));

            reused.reset();
            let reuse_chunk = t.uint_span(1, 15);
            assert!(
                trace_reused_stream(&mut reused, &doc, reuse_chunk)
                    == stream_events_trace(&doc, Flavor::Gfm, reuse_chunk)
            )
        }
    }
}

/// seeded line-ending normalization and fenced code blocks preserve verbatim bodies
#[test]
fn seeded_line_ending_normalization_and_fenced_code_blocks_preserve_verbatim_bodies() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            let block_count = t.uint_span(1, 6);
            let lf_doc = draw_markdown_doc(&mut t, block_count);
            let mixed_doc = draw_mixed_endings(&mut t, &lf_doc);
            let flavor = FLAVORS[t.pick(FLAVORS.len())];
            let options = options_for_flavor(flavor);
            assert_eq_str(
                format!("eol-html-{}", trial),
                to_html_with(&mixed_doc, options),
                to_html_with(&lf_doc, options),
            );
            assert_eq_str(
                format!("eol-ansi-{}", trial),
                to_ansi(&mixed_doc, 60),
                to_ansi(&lf_doc, 60),
            );

            let marker = FENCE_MARKERS[t.pick(FENCE_MARKERS.len())];
            let ch = if matches!(marker, FenceMarker::Backtick) {
                "`"
            } else {
                "~"
            };
            let other = if matches!(marker, FenceMarker::Backtick) {
                "~"
            } else {
                "`"
            };
            let fence_len = t.uint_span(3, 7);
            let open_indent = t.uint_span(0, 3);
            let lang = FENCE_LANGS[t.pick(FENCE_LANGS.len())];
            let fence = repeat(ch, fence_len);
            let open_pad = repeat(" ", open_indent);

            let mut src = Vec::<u8>::with_capacity(256);
            let mut want_body = Vec::<u8>::with_capacity(256);
            src.push_str(format!("{}{}{}\n", open_pad, fence, lang));
            let line_count = t.uint_span(1, 6);
            for _ in 0..line_count {
                let lead = t.uint_span(0, 5);
                let atom = if t.pick(4) == 0 {
                    repeat(ch, fence_len - 1)
                } else if t.pick(4) == 0 {
                    repeat(other, fence_len + 1)
                } else {
                    FENCE_BODY_ATOMS[t.pick(FENCE_BODY_ATOMS.len())].to_string()
                };
                let raw_line = format!("{}{}", repeat(" ", lead), atom);
                src.push_str(&raw_line);
                src.push_byte(b'\n');
                let mut stripped: usize = 0;
                while stripped < open_indent
                    && stripped < raw_line.len()
                    && raw_line.byte(stripped) == b' '
                {
                    stripped += 1
                }
                want_body.push_str(&raw_line[stripped..raw_line.len()]);
                want_body.push_byte(b'\n')
            }
            let close_len = t.uint_span(fence_len, fence_len + 2);
            src.push_str(repeat(ch, close_len));
            src.push_byte(b'\n');

            let escaped = ref_escape_html(want_body.view_of(), EscapeKind::Xhtml);
            let open_tag = if lang.is_empty() {
                "<pre><code>".to_string()
            } else {
                format!("<pre><code class=\"language-{}\">", lang)
            };
            let want_html = format!("{}{}</code></pre>\n", open_tag, escaped);
            assert_eq_str(
                format!("fence-{}", trial),
                to_html_with(src.to_str_lossy(), Options::commonmark()),
                &want_html,
            )
        }
    }
}

/// seeded inline punctuation and UTF-8 stay balanced without raw HTML, and code spans match CommonMark 6.1
#[test]
fn seeded_inline_punctuation_and_utf_8_stay_balanced_without_raw_html_and_code_spans_match_commonmark_6_1()
 {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            let token_count = t.uint_span(4, 36);
            let mut buf = Vec::<u8>::with_capacity(token_count * 4);
            for _ in 0..token_count {
                buf.push_str(INLINE_SOUP_TOKENS[t.pick(INLINE_SOUP_TOKENS.len())])
            }
            let doc = buf.to_str_lossy();
            for flavor in FLAVORS {
                let options = options_for_flavor(flavor);
                let first = to_html_with(&doc, options);
                let second = to_html_with(&doc, options);
                assert!(first == second);
                assert!(!has(&first, "<script"));
                assert!(!has(&first, "<b>"));
                assert!(!has(&first, "<!--"));
                assert!(!has(&first, "href=\"javascript:"));
                assert_balanced_inlines(&format!("soup-{}", trial), &doc, flavor)
            }

            // Code-span single-space stripping and newline folding against CommonMark 6.1 oracle.
            let ticks = repeat("`", t.uint_span(1, 4));
            let lead_spaces = repeat(" ", t.uint_span(0, 2));
            let trail_spaces = repeat(" ", t.uint_span(0, 2));
            let core = if t.pick(4) == 0 { " " } else { "a<b\nc&d" };
            let inner = format!("{}{}{}", lead_spaces, core, trail_spaces);
            let span_doc = format!("x {}{}{} y", ticks, inner, ticks);
            let expected_code = ref_code_span(&inner);
            let want_span = format!("<p>x <code>{}</code> y</p>\n", expected_code);
            assert_eq_str(
                format!("code-span-{}", trial),
                to_html_with(&span_doc, Options::commonmark()),
                &want_span,
            )
        }
    }
}

/// seeded ANSI rendering is deterministic, strips controls, and respects wrapping width
#[test]
fn seeded_ansi_rendering_is_deterministic_strips_controls_and_respects_wrapping_width() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..8 {
            let word_count = t.uint_span(1, 18);
            let width = t.uint_span(12, 60);
            let mut plain = Vec::<u8>::with_capacity(word_count * 8);
            let mut noisy = Vec::<u8>::with_capacity(word_count * 16);
            for i in 0..word_count {
                if i > 0 {
                    plain.push_byte(b' ');
                    noisy.push_byte(b' ')
                }
                let word = SHORT_WORDS[t.pick(SHORT_WORDS.len())];
                plain.push_str(word);
                if t.pick(3) == 0 {
                    noisy.push_str(ANSI_NOISE[t.pick(ANSI_NOISE.len())])
                }
                noisy.push_str(word)
            }
            let plain_text = plain.to_str_lossy();
            let rendered = to_ansi(&plain_text, width);
            assert!(rendered == to_ansi(&plain_text, width));
            assert!(!has_any_c0_or_c1_escape(&rendered));
            for line in lines_views(&rendered) {
                assert_msg(
                    ans_width(line) <= width,
                    format!("ansi {}: line width {} > {}", trial, ans_width(line), width),
                )
            }
            assert_eq_str(
                format!("ansi-words-{}", trial),
                strip_ansi_words(&rendered),
                &plain_text,
            );

            let noisy_rendered = to_ansi(noisy.to_str_lossy(), width);
            assert_eq_str(format!("ansi-noisy-{}", trial), &noisy_rendered, &rendered)
        }
    }
}

/// seeded indent and skip_indent match single-column tab-stop oracle
#[test]
fn seeded_indent_and_skip_indent_match_single_column_tab_stop_oracle() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for _ in 0..16 {
            let ws_len = t.uint_span(0, 10);
            let mut ws = Vec::<u8>::with_capacity(ws_len + 1);
            for _ in 0..ws_len {
                ws.push_byte(if t.bool() { b' ' } else { b'\t' })
            }
            ws.push_byte(b'x');
            let start = Column {
                at: 0,
                col: t.uint_span(0, 3),
                spare: t.uint_span(0, 3),
            };
            let limit = t.uint_span(0, 12);
            let got_col = indent(ws.view_of(), start, limit);
            let want_col = ref_indent(ws.view_of(), start, limit);
            assert!(got_col.at == want_col.at);
            assert!(got_col.col == want_col.col);
            assert!(got_col.spare == want_col.spare);

            let got_skip = skip_indent(ws.view_of(), start);
            let want_skip = ref_indent(ws.view_of(), start, 100);
            assert!(got_skip.at == want_skip.at);
            assert!(got_skip.col == want_skip.col);
            assert!(got_skip.spare == want_skip.spare)
        }
    }
}
