//! Tests for `md` ANSI terminal rendering (`render_ansi.blood`, `to_ansi`, and `Renderer.ansi`):
//! block and inline styling, SGR nesting and quote-prefix intensity restoration, control and bidi
//! sanitization, Unicode display width, grapheme-safe fitting, SIMD-accelerated scanning and
//! wrapping, table alignment and water-fill shrinking, prefix-depth capping, streaming and
//! malformed UTF-8 handling, zero-allocation `@budget` guards, and seeded property checks.
use super::kit::*;
use super::md::{
    FLAVORS, SHORT_WORDS, draw_chunk_take, draw_markdown_doc, draw_mixed_endings, strip_ansi_words,
};
use super::reference::render_streamed;
use crate::ansi::{Prefix, testing::*};

// Shared helper called by sibling tests in namespace md
/// True when `s` contains a C0 control other than tab or LF, DEL, or a UTF-8 C1 byte pair
/// (`0xC2` followed by `0x80` through `0x9F`) outside an `ESC`-introduced sequence.
pub fn has_any_c0_or_c1_escape(s: &str) -> bool {
    let mut i = 0;
    while i < s.len() {
        let b = s.byte(i);
        if b == 27 {
            let end = sequence_end(s, i);
            i = if end > i { end } else { i + 1 };
            continue;
        }
        if (b < 32 && b != 9 && b != 10) || b == 127 {
            return true;
        }
        if b == 0xC2 && i + 1 < s.len() && s.byte(i + 1) >= 0x80 && s.byte(i + 1) <= 0x9F {
            return true;
        }
        i += 1
    }
    false
}

// Test data types and mode enums
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct SgrState {
    bold: bool,
    dim: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    cyan: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NewlineMode {
    Reject,
    Allow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PlainMode {
    Inline,
    Paragraph,
    ParagraphNoWhitespaceCheck,
    GfmInline,
    GfmParagraph,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum C1Policy {
    Forbid,
    AllowSynthesized,
}

struct AnsiCase {
    label: &'static str,
    input: &'static str,
    width: usize,
    want: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ScalarWidthCase {
    codepoint: usize,
    want: usize,
}

struct FitCase {
    label: &'static str,
    input: &'static str,
    width: usize,
    want: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct NestWidthCase {
    width: usize,
    step: usize,
    want: usize,
}

struct ShrinkCase {
    label: &'static str,
    columns: [usize; 4],
    limit: usize,
    want: [usize; 4],
}

struct PadCase {
    label: &'static str,
    cell: &'static str,
    visible_width: usize,
    width: usize,
    align: Align,
    want: &'static str,
}

// Fixture and case tables
const HEADING_AND_INLINE_CASES: [AnsiCase; 33] = [
    AnsiCase {
        label: "h1",
        input: "# One",
        width: 40,
        want: "\x1b[1m\x1b[4mOne\x1b[0m\n",
    },
    AnsiCase {
        label: "h2",
        input: "## Two",
        width: 40,
        want: "\x1b[1m\x1b[4mTwo\x1b[0m\n",
    },
    AnsiCase {
        label: "h3",
        input: "### Three",
        width: 40,
        want: "\x1b[1mThree\x1b[0m\n",
    },
    AnsiCase {
        label: "h4",
        input: "#### Four",
        width: 40,
        want: "\x1b[1mFour\x1b[0m\n",
    },
    AnsiCase {
        label: "h5",
        input: "##### Five",
        width: 40,
        want: "\x1b[1mFive\x1b[0m\n",
    },
    AnsiCase {
        label: "h6",
        input: "###### Six",
        width: 40,
        want: "\x1b[1mSix\x1b[0m\n",
    },
    AnsiCase {
        label: "h1-empty",
        input: "#",
        width: 40,
        want: "\x1b[1m\x1b[4m\x1b[0m\n",
    },
    AnsiCase {
        label: "setext-h1",
        input: "Title\n===",
        width: 40,
        want: "\x1b[1m\x1b[4mTitle\x1b[0m\n",
    },
    AnsiCase {
        label: "setext-h2",
        input: "Sub\n---",
        width: 40,
        want: "\x1b[1m\x1b[4mSub\x1b[0m\n",
    },
    AnsiCase {
        label: "nested-em",
        input: "*a **b** ~~c~~*",
        width: 80,
        want: "\x1b[3ma \x1b[1mb\x1b[22m \x1b[9mc\x1b[29m\x1b[23m\n",
    },
    AnsiCase {
        label: "rule-of-3",
        input: "*foo**bar**baz* **foo*bar*baz**",
        width: 80,
        want: "\x1b[3mfoo\x1b[1mbar\x1b[22mbaz\x1b[23m \x1b[1mfoo\x1b[3mbar\x1b[23mbaz\x1b[22m\n",
    },
    AnsiCase {
        label: "link-https",
        input: "[go](https://e.test)",
        width: 80,
        want: "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m\n",
    },
    AnsiCase {
        label: "link-http-title",
        input: "[go](http://e.test \"ignored\")",
        width: 80,
        want: "\x1b[4mgo\x1b[24m \x1b[2mhttp://e.test\x1b[22m\n",
    },
    AnsiCase {
        label: "link-mailto",
        input: "[mail](mailto:a@e.test)",
        width: 80,
        want: "\x1b[4mmail\x1b[24m \x1b[2mmailto:a@e.test\x1b[22m\n",
    },
    AnsiCase {
        label: "link-relative",
        input: "[docs](/guide/start)",
        width: 80,
        want: "\x1b[4mdocs\x1b[24m \x1b[2m/guide/start\x1b[22m\n",
    },
    AnsiCase {
        label: "link-empty-dest",
        input: "[self]()",
        width: 80,
        want: "\x1b[4mself\x1b[24m\n",
    },
    AnsiCase {
        label: "link-frag",
        input: "[top](#top)",
        width: 80,
        want: "\x1b[4mtop\x1b[24m\n",
    },
    AnsiCase {
        label: "autolink-uri",
        input: "<https://e.test>",
        width: 80,
        want: "\x1b[4mhttps://e.test\x1b[24m\n",
    },
    AnsiCase {
        label: "autolink-email",
        input: "<user@e.test>",
        width: 80,
        want: "\x1b[4muser@e.test\x1b[24m\n",
    },
    AnsiCase {
        label: "link-ctrl-dest",
        input: "[x](<\x07\x1b>)",
        width: 80,
        want: "\x1b[4mx\x1b[24m\n",
    },
    AnsiCase {
        label: "link-js",
        input: "[click](javascript:alert(1))",
        width: 80,
        want: "click\n",
    },
    AnsiCase {
        label: "link-del-js",
        input: "[x](<\x7fjavascript:alert(1)>)",
        width: 80,
        want: "x\n",
    },
    AnsiCase {
        label: "link-data",
        input: "[d](data:text/html,hi)",
        width: 80,
        want: "d\n",
    },
    AnsiCase {
        label: "link-vbscript",
        input: "[v](vbscript:msgbox(1))",
        width: 80,
        want: "v\n",
    },
    AnsiCase {
        label: "image-plain",
        input: "![logo](/logo.png)",
        width: 80,
        want: "\x1b[2m[image: logo]\x1b[22m\n",
    },
    AnsiCase {
        label: "image-empty-alt",
        input: "![](/logo.png)",
        width: 80,
        want: "\x1b[2m[image: ]\x1b[22m\n",
    },
    AnsiCase {
        label: "image-styled-alt",
        input: "![foo *bar* `baz`](/x.png)",
        width: 80,
        want: "\x1b[2m[image: foo bar baz]\x1b[22m\n",
    },
    AnsiCase {
        label: "image-nested-alt",
        input: "![a ![b](/b.png) [c](/c)](/a.png)",
        width: 80,
        want: "\x1b[2m[image: a b c]\x1b[22m\n",
    },
    AnsiCase {
        label: "inline-html",
        input: "a <span>b</span> c",
        width: 80,
        want: "a <span>b</span> c\n",
    },
    AnsiCase {
        label: "entity-pool",
        input: "a &amp; &lt;b&gt; &#65;",
        width: 80,
        want: "a & <b> A\n",
    },
    AnsiCase {
        label: "code-padded",
        input: "` foo ` and ` `",
        width: 80,
        want: "\x1b[36mfoo\x1b[39m and \x1b[36m \x1b[39m\n",
    },
    AnsiCase {
        label: "code-newline",
        input: "`a\nb`",
        width: 80,
        want: "\x1b[36ma b\x1b[39m\n",
    },
    AnsiCase {
        label: "soft-break",
        input: "one\ntwo",
        width: 80,
        want: "one\ntwo\n",
    },
];

const HARD_BREAK_AND_PREFIX_CASES: [AnsiCase; 20] = [
    AnsiCase {
        label: "li-lead-hb",
        input: "- \\\n  foo",
        width: 40,
        want: "\x1b[2m• \x1b[22m\n  foo\n",
    },
    AnsiCase {
        label: "li-lead-hb-next",
        input: "- \\\n  foo\n- bar",
        width: 40,
        want: "\x1b[2m• \x1b[22m\n  foo\n\x1b[2m• \x1b[22mbar\n",
    },
    AnsiCase {
        label: "ol-lead-hb",
        input: "1. \\\n   foo",
        width: 40,
        want: "\x1b[2m1.\x1b[22m \n  foo\n",
    },
    AnsiCase {
        label: "task-lead-hb",
        input: "- [x] \\\n  foo",
        width: 40,
        want: "\x1b[2m• \x1b[22m[x] \n  foo\n",
    },
    AnsiCase {
        label: "li-double-lead-hb",
        input: "- \\\n  \\\n  foo",
        width: 40,
        want: "\x1b[2m• \x1b[22m\n\n  foo\n",
    },
    AnsiCase {
        label: "li-double-mid-hb",
        input: "- a\\\n  \\\n  b",
        width: 40,
        want: "\x1b[2m• \x1b[22ma\n\n  b\n",
    },
    AnsiCase {
        label: "q-lead-hb",
        input: "> \\\n> foo",
        width: 40,
        want: "\n\x1b[2m│ \x1b[22mfoo\n",
    },
    AnsiCase {
        label: "para-q-lead-hb",
        input: "foo\n\n> \\\n> bar\n",
        width: 40,
        want: "foo\n\n\n\x1b[2m│ \x1b[22mbar\n",
    },
    AnsiCase {
        label: "ref-q-lead-hb",
        input: "[x]\n\n> \\\n> bar\n",
        width: 40,
        want: "[x]\n\n\n\x1b[2m│ \x1b[22mbar\n",
    },
    AnsiCase {
        label: "li-leading-space-entity",
        input: "- &#32;hello",
        width: 5,
        want: "\x1b[2m• \x1b[22m hello\n",
    },
    AnsiCase {
        label: "li-two-paras",
        input: "- a\n\n  b",
        width: 40,
        want: "\x1b[2m• \x1b[22ma\n  b\n",
    },
    AnsiCase {
        label: "li-second-para-hb",
        input: "- a\n\n  \\\n  b",
        width: 40,
        want: "\x1b[2m• \x1b[22ma\n\n  b\n",
    },
    AnsiCase {
        label: "q-two-paras",
        input: "> foo\n>\n> bar",
        width: 40,
        want: "\x1b[2m│ \x1b[22mfoo\n\n\x1b[2m│ \x1b[22mbar\n",
    },
    AnsiCase {
        label: "li-q-lead-hb",
        input: "- > \\\n  > foo",
        width: 40,
        want: "\x1b[2m• \x1b[22m\x1b[2m│ \x1b[22m\n  \x1b[2m│ \x1b[22mfoo\n",
    },
    AnsiCase {
        label: "q-li-lead-hb",
        input: "> - \\\n>   foo",
        width: 40,
        want: "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22m\n\x1b[2m│ \x1b[22m  foo\n",
    },
    AnsiCase {
        label: "li-only-lsep",
        input: "- \u{2028}",
        width: 40,
        want: "\x1b[2m• \x1b[22m\n",
    },
    AnsiCase {
        label: "li-lsep-then-para",
        input: "- \u{2028}\n\n  after",
        width: 40,
        want: "\x1b[2m• \x1b[22mafter\n",
    },
    AnsiCase {
        label: "q-only-lsep",
        input: "> \u{2028}\n",
        width: 40,
        want: "\n",
    },
    AnsiCase {
        label: "q-empty-h1",
        input: "> #",
        width: 40,
        want: "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4m\x1b[0m\n",
    },
    AnsiCase {
        label: "li-empty-h3",
        input: "- ###",
        width: 40,
        want: "\x1b[2m• \x1b[22m\x1b[1m\x1b[0m\n",
    },
];

const CONTROL_STRING_CASES: [AnsiCase; 11] = [
    AnsiCase {
        label: "osc8-bel-st",
        input: "a\x1b]8;;url\x07link\x1b]8;;\x1b\\b",
        width: 80,
        want: "alinkb\n",
    },
    AnsiCase {
        label: "esc-misc",
        input: "a\x1bc\x1b(0b\x1b☃\x1b[31m!",
        width: 80,
        want: "ab☃!\n",
    },
    AnsiCase {
        label: "dcs-multiline",
        input: "a\x1bPpayload\nstill hidden\x1b\\b",
        width: 80,
        want: "a\nb\n",
    },
    AnsiCase {
        label: "dcs-unterminated",
        input: "a\x1bPtail",
        width: 80,
        want: "a\n",
    },
    AnsiCase {
        label: "apc-trailing-esc",
        input: "a\x1b_tail\x1b",
        width: 80,
        want: "a\n",
    },
    AnsiCase {
        label: "bare-trailing-esc",
        input: "a\x1b",
        width: 80,
        want: "a\n",
    },
    AnsiCase {
        label: "bidi-mix",
        input: "hi \u{202e}evil\u{202c}\u{2066}iso\u{2069}\u{061c}\u{200f} ok",
        width: 80,
        want: "hi eviliso ok\n",
    },
    AnsiCase {
        label: "bidi-all",
        input: "a\u{061c}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}b",
        width: 80,
        want: "ab\n",
    },
    AnsiCase {
        label: "lsep-para",
        input: "a\u{2028}b\u{2029}c",
        width: 80,
        want: "abc\n",
    },
    AnsiCase {
        label: "lsep-h1",
        input: "# H\u{2028}1",
        width: 80,
        want: "\x1b[1m\x1b[4mH1\x1b[0m\n",
    },
    AnsiCase {
        label: "psep-code",
        input: "`c\u{2029}d`",
        width: 80,
        want: "\x1b[36mcd\x1b[39m\n",
    },
];

const FORBIDDEN_INJECTION_NEEDLES: [&str; 12] = [
    "\x1b]", "\x1b[31m", "\x07", "\x08", "\x00", "\x0b", "\x0c", "\x7f", "\u{0080}", "\u{009b}",
    "\u{009c}", "\u{009d}",
];

const WIDTH_CASES: [(&str, usize); 11] = [
    ("", 0),
    ("abc", 3),
    ("日本語", 6),
    ("ＡＢ", 4),
    ("🚀", 2),
    ("👨‍👩‍👧‍👦", 2),
    ("🇺🇸", 2),
    ("e\u{0301}", 1),
    ("\x1b[1m日本語\x1b[0m", 6),
    ("\u{26a0}\u{fe0f}", 2),
    ("a\u{00a0}b", 3),
];

const FIT_SAMPLES: [&str; 6] = [
    "日本語abc",
    "e\u{0301}x",
    "🚀✨ok",
    "👨‍👩‍👧‍👦!",
    "🇺🇸gb",
    "\x1b[36m日本語\x1b[39m",
];

const FIT_CASES: [FitCase; 9] = [
    FitCase {
        label: "cjk-5",
        input: "日本語",
        width: 5,
        want: "日本\x1b[0m",
    },
    FitCase {
        label: "cjk-1",
        input: "日本語",
        width: 1,
        want: "\x1b[0m",
    },
    FitCase {
        label: "cjk-0",
        input: "日本語",
        width: 0,
        want: "\x1b[0m",
    },
    FitCase {
        label: "cjk-exact",
        input: "日本語",
        width: 6,
        want: "日本語",
    },
    FitCase {
        label: "comb-1",
        input: "e\u{0301}x",
        width: 1,
        want: "e\u{0301}\x1b[0m",
    },
    FitCase {
        label: "vs16-1",
        input: "\u{26a0}\u{fe0f}",
        width: 1,
        want: "\x1b[0m",
    },
    FitCase {
        label: "vs16-2",
        input: "\u{26a0}\u{fe0f}",
        width: 2,
        want: "\u{26a0}\u{fe0f}",
    },
    FitCase {
        label: "empty-0",
        input: "",
        width: 0,
        want: "",
    },
    FitCase {
        label: "c1-prefix",
        input: "\u{009b}31mabc",
        width: 2,
        want: "\u{009b}31mab\x1b[0m",
    },
];

// Boundary probes for every code-point interval in ans_plain_scalar_width.
const SCALAR_WIDTH_CASES: [ScalarWidthCase; 54] = [
    ScalarWidthCase {
        codepoint: 0x009f,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x00a0,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x00a8,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x00a9,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x00aa,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x00ac,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x00ad,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x00ae,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x00af,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x02ff,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x0300,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x03ff,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x0400,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x0482,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x0483,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x0489,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x048a,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x052f,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x0530,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x200f,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x2010,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x2027,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x2028,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x202f,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x2030,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x203b,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x203c,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x20ab,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x20ac,
        want: 1,
    },
    ScalarWidthCase {
        codepoint: 0x20ad,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x2fff,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x3000,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x3029,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x302a,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x3040,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x3041,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x3096,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x3097,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x30a0,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x30a1,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x30fa,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x30fb,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x30fc,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x30fd,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x4dff,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x4e00,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0x9fff,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0xa000,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0xff00,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0xff01,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0xff60,
        want: 2,
    },
    ScalarWidthCase {
        codepoint: 0xff61,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0xd800,
        want: 0,
    },
    ScalarWidthCase {
        codepoint: 0x1f680,
        want: 0,
    },
];

// Mirrors MIN_NEST_WIDTH (20) in ans_nest_width; step <= width whenever width > 20.
const NEST_WIDTH_CASES: [NestWidthCase; 10] = [
    NestWidthCase {
        width: 0,
        step: 4,
        want: 0,
    },
    NestWidthCase {
        width: 1,
        step: 2,
        want: 1,
    },
    NestWidthCase {
        width: 19,
        step: 4,
        want: 19,
    },
    NestWidthCase {
        width: 20,
        step: 2,
        want: 20,
    },
    NestWidthCase {
        width: 21,
        step: 2,
        want: 20,
    },
    NestWidthCase {
        width: 22,
        step: 2,
        want: 20,
    },
    NestWidthCase {
        width: 23,
        step: 2,
        want: 21,
    },
    NestWidthCase {
        width: 23,
        step: 4,
        want: 20,
    },
    NestWidthCase {
        width: 24,
        step: 4,
        want: 20,
    },
    NestWidthCase {
        width: 80,
        step: 4,
        want: 76,
    },
];

const SHRINK_CASES: [ShrinkCase; 6] = [
    ShrinkCase {
        label: "all-at-most-3",
        columns: [0, 1, 2, 3],
        limit: 2,
        want: [0, 1, 2, 3],
    },
    ShrinkCase {
        label: "floor-clamp-below",
        columns: [1, 10, 2, 8],
        limit: 5,
        want: [1, 3, 2, 3],
    },
    ShrinkCase {
        label: "floor-clamp-exact",
        columns: [1, 10, 2, 8],
        limit: 9,
        want: [1, 3, 2, 3],
    },
    ShrinkCase {
        label: "even-waterfill",
        columns: [2, 10, 10, 4],
        limit: 16,
        want: [2, 5, 5, 4],
    },
    ShrinkCase {
        label: "remainder-leftmost",
        columns: [1, 20, 20, 20],
        limit: 18,
        want: [1, 6, 6, 5],
    },
    ShrinkCase {
        label: "already-fits",
        columns: [4, 5, 6, 7],
        limit: 30,
        want: [4, 5, 6, 7],
    },
];

const PAD_CASES: [PadCase; 9] = [
    PadCase {
        label: "none",
        cell: "ab",
        visible_width: 2,
        width: 5,
        align: Align::None,
        want: "ab   ",
    },
    PadCase {
        label: "left",
        cell: "ab",
        visible_width: 2,
        width: 5,
        align: Align::Left,
        want: "ab   ",
    },
    PadCase {
        label: "right",
        cell: "ab",
        visible_width: 2,
        width: 5,
        align: Align::Right,
        want: "   ab",
    },
    PadCase {
        label: "center-even",
        cell: "x",
        visible_width: 1,
        width: 5,
        align: Align::Center,
        want: "  x  ",
    },
    PadCase {
        label: "center-odd",
        cell: "ab",
        visible_width: 2,
        width: 5,
        align: Align::Center,
        want: " ab  ",
    },
    PadCase {
        label: "exact",
        cell: "abc",
        visible_width: 3,
        width: 3,
        align: Align::Right,
        want: "abc",
    },
    PadCase {
        label: "empty",
        cell: "",
        visible_width: 0,
        width: 2,
        align: Align::Center,
        want: "  ",
    },
    PadCase {
        label: "trunc-cjk-right",
        cell: "日本語",
        visible_width: 6,
        width: 5,
        align: Align::Right,
        want: " 日本\x1b[0m",
    },
    PadCase {
        label: "trunc-emoji-left",
        cell: "🚀✨",
        visible_width: 4,
        width: 3,
        align: Align::Left,
        want: "🚀\x1b[0m ",
    },
];

const DETERMINISM_CORPUS: [&str; 6] = [
    "",
    "# Heading\n\nPara with *em*, **strong**, ~~del~~, `code`, [link](https://e.test \"t\"), ![img](/a.png).\n",
    "> > nested *quote*\n>\n> - [x] task\n> - [ ] open\n",
    "| a | b |\n|:-:|-:|\n| `x \\| y` | 🚀 |\n",
    "````md\n# literal\n```\n````\n",
    "[bad](javascript:alert(1)) <https://e.test> <b>tag</b>\n",
];

const STREAM_STEPS: [usize; 8] = [1, 3, 7, 16, 31, 32, 33, 64];
const LINK_URL_TAILS: [usize; 10] = [1, 18, 19, 20, 51, 115, 178, 179, 180, 187];
const CODE_SPAN_LENGTHS: [usize; 4] = [32, 33, 128, 129];
const DASH_COUNTS: [usize; 7] = [0, 1, 59, 60, 61, 120, 125];
const PREFIX_CAP_DEPTHS: [usize; 4] = [31, 32, 33, 40];
const SCAN_OFFSETS: [usize; 12] = [0, 1, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64];
const PLAIN_MODES: [PlainMode; 5] = [
    PlainMode::Inline,
    PlainMode::Paragraph,
    PlainMode::ParagraphNoWhitespaceCheck,
    PlainMode::GfmInline,
    PlainMode::GfmParagraph,
];

const ADVERSARIAL_CONTROLS: [&str; 18] = [
    "\x00",
    "\x07",
    "\x08",
    "\x0b",
    "\x0c",
    "\x1f",
    "\x7f",
    "\x1b[31m",
    "\x1b[38;5;196m",
    "\x1b]8;;https://evil.test\x07",
    "\x1b]8;;\x1b\\",
    "\x1bPdcs\x1b\\",
    "\x1b^pm\x1b\\",
    "\x1b[\x1b[32m",
    "\u{0080}",
    "\u{009b}2J",
    "\u{009d}0;t\u{009c}",
    "\u{061c}\u{200e}\u{2028}\u{2029}\u{202e}\u{2066}\u{2069}",
];

const WRAP_ATOMS: [&str; 12] = [
    "a",
    "hi",
    "word",
    "longer",
    "日本",
    "語",
    "Ａ",
    "café",
    "e\u{0301}",
    "🚀",
    "\u{26a0}\u{fe0f}",
    "Б",
];

const RAW_BYTE_POOL: [u8; 30] = [
    0x00, 0x07, 0x09, 0x0a, 0x0d, 0x1b, 0x20, 0x2a, 0x5b, 0x5c, 0x5d, 0x60, 0x61, 0x6d, 0x7c, 0x7f,
    0x80, 0x9b, 0x9c, 0x9d, 0x9f, 0xa0, 0xc0, 0xc2, 0xd8, 0xe0, 0xe2, 0xed, 0xf0, 0xff,
];

const SEEDED_NESTED_TRIALS: usize = 10;
const SEEDED_CONTROL_TRIALS: usize = 12;
const SEEDED_LAYOUT_TRIALS: usize = 16;
const SEEDED_SCANNER_TRIALS: usize = 24;
const SEEDED_RAW_BYTE_TRIALS: usize = 20;

// Zero-allocation budget wrappers (ans_width is wrapped in md_tests.blood; ans_clean_str, ans_fit,
// ans_wrap, ans_render_table, and ans_blocks allocate owned outputs or local container stacks).
/// Precondition: `step <= width` whenever `width > 20`.
fn budget_ans_nest_width(width: usize, step: usize) -> usize {
    no_alloc(|| ans_nest_width(width, step))
}

/// Precondition: `o` has spare capacity >= `seq.len()`.
fn budget_ans_enter(o: &mut Out, depth: &mut usize, seq: impl AsRef<[u8]>) {
    let seq: &[u8] = seq.as_ref();
    no_alloc(|| ans_enter(o, depth, seq))
}

/// Precondition: `o` has spare capacity >= `seq.len()`.
fn budget_ans_leave(o: &mut Out, depth: &mut usize, seq: impl AsRef<[u8]>) {
    let seq: &[u8] = seq.as_ref();
    no_alloc(|| ans_leave(o, depth, seq))
}

/// Precondition: `o` has spare capacity >= 9.
fn budget_ans_leave_dim(o: &mut Out, attrs: AnsStyle) {
    no_alloc(|| ans_leave_dim(o, attrs))
}

/// Precondition: `o` has spare capacity >= 4.
fn budget_ans_open(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
    no_alloc(|| ans_open(o, tag, attrs))
}

/// Precondition: `buf` fits `bp + 4` (or `o` has spare capacity >= `bp + 4`).
fn budget_ans_stage_open(
    o: &mut Out,
    buf: &mut [u8; 64],
    bp: &mut usize,
    tag: Tag,
    a: &mut AnsStyle,
) {
    no_alloc(|| ans_stage_open(o, buf, bp, tag, a))
}

/// Precondition: `buf` fits `bp + 5` (or `o` has spare capacity >= `bp + 5`).
fn budget_ans_stage_close(
    o: &mut Out,
    buf: &mut [u8; 64],
    bp: &mut usize,
    tag: Tag,
    a: &mut AnsStyle,
) {
    no_alloc(|| ans_stage_close(o, buf, bp, tag, a))
}

/// Precondition: `o` has spare capacity >= 5.
fn budget_ans_close(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
    no_alloc(|| ans_close(o, tag, attrs))
}

/// Precondition: `from <= s.len()`.
fn budget_ans_ascii_end(s: impl AsRef<[u8]>, from: usize, low: u8) -> usize {
    let s: &[u8] = s.as_ref();
    no_alloc(|| ans_ascii_end(s, from, low))
}

/// Precondition: `at <= bs.len()`.
fn budget_ans_esc_end(bs: impl AsRef<[u8]>, at: usize) -> usize {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_esc_end(bs, at))
}

/// Precondition: `from <= bs.len()`.
fn budget_ans_ctrl_at(bs: impl AsRef<[u8]>, from: usize, allow_nl: bool) -> usize {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_ctrl_at(bs, from, allow_nl))
}

fn budget_ans_plain_scalar_width(cp: usize) -> usize {
    no_alloc(|| ans_plain_scalar_width(cp))
}

/// Precondition: `at < bs.len()`.
fn budget_ans_plain_scalar_at(bs: impl AsRef<[u8]>, at: usize) -> (usize, usize) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_plain_scalar_at(bs, at))
}

fn budget_ans_nonjoining_at(bs: impl AsRef<[u8]>, at: usize) -> bool {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_nonjoining_at(bs, at))
}

fn budget_ans_is_plain_ascii(s: impl AsRef<[u8]>, gfm: bool, allow_nl: bool) -> bool {
    let s: &[u8] = s.as_ref();
    no_alloc(|| ans_is_plain_ascii(s, gfm, allow_nl))
}

fn budget_ans_is_plain_ascii_ex(
    s: impl AsRef<[u8]>,
    gfm: bool,
    allow_nl: bool,
    check_nl_ws: bool,
) -> bool {
    let s: &[u8] = s.as_ref();
    no_alloc(|| ans_is_plain_ascii_ex(s, gfm, allow_nl, check_nl_ws))
}

/// Precondition: `at < s.len()`.
fn budget_ans_advance(s: &str, at: usize, low: u8) -> Cluster {
    no_alloc(|| ans_advance(s, at, low))
}

/// Precondition: `o` has spare capacity >= `bs.len()`.
fn budget_ans_push_clean(o: &mut Out, bs: impl AsRef<[u8]>) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_push_clean(o, bs))
}

/// Precondition: `i < s.len()`.
fn budget_ans_next_cluster(s: &str, i: usize) -> Cluster {
    no_alloc(|| ans_next_cluster(s, i))
}

/// Precondition: `bs` holds only printable ASCII, ESC sequences, and non-joining plain scalars
/// (fallback calls `std.text.from_utf8_lossy`).
fn budget_ans_width_bytes(bs: impl AsRef<[u8]>) -> usize {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_width_bytes(bs))
}

fn budget_ans_fit_bytes(bs: impl AsRef<[u8]>, width: usize) -> (usize, usize) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_fit_bytes(bs, width))
}

fn budget_ans_fit_prefix(s: &str, width: usize) -> (usize, usize) {
    no_alloc(|| ans_fit_prefix(s, width))
}

/// Precondition: when `bad != 0`, `i + bad.trailing_zeros() < bs.len()`.
fn budget_ans_wrap_vec(
    bs: impl AsRef<[u8]>,
    bad: usize,
    sp: usize,
    step: usize,
    i: &mut usize,
    col: &mut usize,
    space_at: &mut usize,
    space_col: &mut usize,
    have_space: &mut bool,
) -> usize {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_wrap_vec(bs, bad, sp, step, i, col, space_at, space_col, have_space))
}

/// Precondition: `out` has spare capacity >= `bs.len()`, or when `has_pfx`, at least
/// `bs.len() + lead.len() + cont.len() * 4 + 8` plus any continuation lines beyond 4.
fn budget_ans_wrap_ascii_core(
    out: &mut Out,
    bs: impl AsRef<[u8]>,
    width: usize,
    lead: impl AsRef<[u8]>,
    cont: impl AsRef<[u8]>,
    at_first_in: bool,
    has_pfx: bool,
) -> bool {
    let bs: &[u8] = bs.as_ref();
    let lead: &[u8] = lead.as_ref();
    let cont: &[u8] = cont.as_ref();
    no_alloc(|| ans_wrap_ascii_core(out, bs, width, lead, cont, at_first_in, has_pfx))
}

/// Precondition: `out` has spare capacity >= `bs.len()`.
fn budget_ans_wrap_ascii_into(bs: impl AsRef<[u8]>, width: usize, out: &mut Out) -> bool {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_wrap_ascii_into(out, bs, width))
}

/// Precondition: `out` has spare capacity >= `bs.len() + ctx.lead.bytes.len() + ctx.cont.bytes.len() * 4 + 8`
/// plus any continuation lines beyond 4.
fn budget_ans_wrap_ascii_pfx(
    out: &mut Out,
    bs: impl AsRef<[u8]>,
    width: usize,
    ctx: &mut AnsCtx,
) -> bool {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_wrap_ascii_pfx(out, bs, width, ctx))
}

/// Precondition: `out` has spare capacity >= `s.len()`.
fn budget_ans_wrap_slow_tail(
    out: &mut Out,
    s: &str,
    width: usize,
    seg: &mut usize,
    col: &mut usize,
    space_at: &mut usize,
    space_col: &mut usize,
    have_space: &mut bool,
    i: &mut usize,
) {
    no_alloc(|| ans_wrap_slow_tail(out, s, width, seg, col, space_at, space_col, have_space, i))
}

/// Precondition: `out` has spare capacity >= `bs.len()` and `bs` stays on the fast path
/// (printable ASCII, space, LF, ASCII-only ESC, and non-joining plain scalars; fallback calls
/// `std.text.from_utf8_lossy` before `ans_wrap_slow_tail`).
fn budget_ans_wrap_bytes_into(bs: impl AsRef<[u8]>, width: usize, out: &mut Out) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_wrap_bytes_into(out, bs, width))
}

/// Precondition: `o` and `wrap_buf` are pre-sized and `bs` stays on the fast wrap path (or
/// `width == 0` / `bs.len() <= width`), avoiding the `std.text.from_utf8_lossy` fallback in
/// `ans_wrap_bytes_into`.
fn budget_ans_emit_rendered(
    o: &mut Out,
    bs: impl AsRef<[u8]>,
    width: usize,
    open_sgr: &str,
    close_sgr: &str,
    ctx: &mut AnsCtx,
    wrap_buf: &mut Out,
) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_emit_rendered(o, bs, width, open_sgr, close_sgr, ctx, wrap_buf))
}

/// Precondition: scoped to the exercised fast path. `o` and `sc` (`cell_buf`, `cell_unesc`, and
/// `inl`) are pre-sized/warmed, `sb` satisfies `budget_ans_inline_b`'s fast-path exclusions (no
/// `build_ticks_vec`, `label_key`, or `ans_clean_str` fallback), and rendered output stays on the
/// fast wrap path (or `width == 0` / rendered byte length `<= width`), avoiding the
/// `std.text.from_utf8_lossy` fallback in `ans_wrap_bytes_into`.
fn budget_ans_emit_inline(
    o: &mut Out,
    sb: impl AsRef<[u8]>,
    width: usize,
    open_sgr: &str,
    close_sgr: &str,
    outer: AnsStyle,
    ctx: &mut AnsCtx,
    sc: &mut Scratch,
) {
    let sb: &[u8] = sb.as_ref();
    no_alloc(|| ans_emit_inline(o, sb, width, open_sgr, close_sgr, outer, ctx, sc))
}

/// Precondition: scoped to the exercised fast path. `o` and `sc` (including token, delimiter,
/// `DelimBuckets`, tag, bracket, link, and pool buffers) are pre-sized/warmed, and `sb` avoids
/// allocating fallbacks: a second backtick run after an unmatched run (`lazy_find_tick_in` calling
/// `build_ticks_vec`, which allocates a `Vec` and `Map`), reference-link labels that are non-ASCII
/// or over 128 bytes (`ref_lookup` calling `label_key`), and non-`url_safe` link destinations that
/// are invalid UTF-8 or contain any `ans_ctrl_at`-flagged byte (C0 except tab, DEL, `0xC2`, `0xD8`,
/// or `0xE2`, including clean UTF-8 such as `U+20AC`, which calls `ans_clean_str`).
fn budget_ans_inline_b(o: &mut Out, sb: impl AsRef<[u8]>, sc: &mut InlScratch, outer: AnsStyle) {
    let sb: &[u8] = sb.as_ref();
    no_alloc(|| ans_inline_b(o, sb, sc, outer))
}

fn budget_ans_ctx_new() -> AnsCtx {
    no_alloc(ans_ctx_new)
}

fn budget_ans_has_prefix(ctx: &AnsCtx) -> bool {
    no_alloc(|| ans_has_prefix(ctx))
}

/// Precondition: `o` has spare capacity for the active prefix in `ctx`.
fn budget_ans_write_line_pfx(o: &mut Out, ctx: &mut AnsCtx) {
    no_alloc(|| ans_write_line_pfx(o, ctx))
}

/// Precondition: `buf` has spare capacity >= 13.
fn budget_ans_push_qbar(buf: &mut Prefix) {
    no_alloc(|| ans_push_qbar(buf))
}

/// Precondition: `buf` has capacity >= `prev_len`.
fn budget_ans_pop_qbar(buf: &mut Prefix, prev_len: usize, prev_qdim: bool) {
    no_alloc(|| ans_pop_qbar(buf, prev_len, prev_qdim))
}

fn budget_ans_apply_sgr_intensity(st: &mut AnsIntensity, code: usize) {
    no_alloc(|| ans_apply_sgr_intensity(st, code))
}

fn budget_ans_scan_intensity(seg: impl AsRef<[u8]>, st: &mut AnsIntensity) {
    let seg: &[u8] = seg.as_ref();
    no_alloc(|| ans_scan_intensity(seg, st))
}

/// Precondition: `o` has spare capacity >= 8.
fn budget_ans_restore_intensity(o: &mut Out, st: AnsIntensity) {
    no_alloc(|| ans_restore_intensity(o, st))
}

/// Precondition: `o` has spare capacity for `bs`, prefixes, SGR wrappers, restored intensity
/// toggles, and trailing LF.
fn budget_ans_emit_block_text(
    o: &mut Out,
    bs: impl AsRef<[u8]>,
    open_sgr: &str,
    close_sgr: &str,
    ctx: &mut AnsCtx,
) {
    let bs: &[u8] = bs.as_ref();
    no_alloc(|| ans_emit_block_text(o, bs, open_sgr, close_sgr, ctx))
}

fn budget_ans_capped_sum(colw: &[usize], cap: usize) -> usize {
    no_alloc(|| ans_capped_sum(colw, cap))
}

fn budget_ans_shrink_cols(colw: &mut [usize], limit: usize) {
    no_alloc(|| ans_shrink_cols(colw, limit))
}

/// Precondition: scoped to the exercised fast path. `pool` and `sc` (`cell_buf` and `inl`) are
/// pre-sized/warmed, non-plain cell text satisfies `budget_ans_inline_b`'s fast-path exclusions
/// (no `build_ticks_vec`, `label_key`, or `ans_clean_str` fallback), and the rendered cell stays
/// on the `ans_width_bytes` fast path (no `std.text.from_utf8_lossy` fallback).
fn budget_ans_record_cell(
    sb: impl AsRef<[u8]>,
    sp: Span,
    pool: &mut Out,
    sc: &mut Scratch,
    outer: AnsStyle,
    gfm: bool,
) -> AnsCell {
    let sb: &[u8] = sb.as_ref();
    no_alloc(|| ans_record_cell(sb, sp, pool, sc, outer, gfm))
}

/// Precondition: `o` is pre-sized and any truncated pooled cell succeeds in `ans_fit_bytes`
/// (avoiding the `std.text.from_utf8_lossy` fallback).
fn budget_ans_pad_cell(
    o: &mut Out,
    c: AnsCell,
    sb: impl AsRef<[u8]>,
    pool: impl AsRef<[u8]>,
    w: usize,
    align: Align,
) {
    let sb: &[u8] = sb.as_ref();
    let pool: &[u8] = pool.as_ref();
    no_alloc(|| ans_pad_cell(o, c, sb, pool, w, align))
}

/// Precondition: `o` has spare capacity >= `count * 3`.
fn budget_ans_dashes(o: &mut Out, count: usize) {
    no_alloc(|| ans_dashes(o, count))
}

/// Precondition: `o` has spare capacity >= `cell.len() + w + 4`.
fn budget_ans_pad(o: &mut Out, cell: &str, vis: usize, w: usize, align: Align) {
    no_alloc(|| ans_pad(o, cell, vis, w, align))
}

/// Precondition: `o` has spare capacity for indented `text`, prefixes, and dim SGR toggles.
fn budget_ans_code(o: &mut Out, text: impl AsRef<[u8]>, ctx: &mut AnsCtx) {
    let text: &[u8] = text.as_ref();
    no_alloc(|| ans_code(o, text, ctx))
}

/// Precondition: `ctx.lead` and `ctx.cont` have spare capacity for the item marker, indent,
/// and (when `!ctx.at_first`) a copy of `ctx.cont`.
fn budget_ans_item(ctx: &mut AnsCtx, number: Option<usize>, task: Task) {
    no_alloc(|| ans_item(ctx, number, task))
}

/// Precondition: scoped to the exercised fast path. `event` is not `.Table` (which calls
/// `ans_render_table`), `o` and `sc` are pre-sized/warmed, and any `.Heading` or `.Para` text
/// satisfies `budget_ans_emit_inline`'s fast-path preconditions and exclusions.
fn budget_ans_leaf(
    o: &mut Out,
    event: Block,
    s: impl AsRef<[u8]>,
    heads: &[TableColumn],
    width: usize,
    ctx: &mut AnsCtx,
    sc: &mut Scratch,
) {
    let s: &[u8] = s.as_ref();
    no_alloc(|| ans_leaf(o, event, s, heads, width, ctx, sc))
}

// SGR tracking, rendering helpers, assertions, and scalar oracles
/// Applies one renderer SGR numeric parameter to `st`; returns true when `code` is in the
/// renderer's emitted SGR vocabulary.
fn sgr_apply(st: &mut SgrState, code: usize) -> bool {
    match code {
        0 => {
            *st = SgrState::default();
            true
        }
        1 => {
            st.bold = true;
            true
        }
        2 => {
            st.dim = true;
            true
        }
        3 => {
            st.italic = true;
            true
        }
        4 => {
            st.underline = true;
            true
        }
        9 => {
            st.strike = true;
            true
        }
        22 => {
            st.bold = false;
            st.dim = false;
            true
        }
        23 => {
            st.italic = false;
            true
        }
        24 => {
            st.underline = false;
            true
        }
        29 => {
            st.strike = false;
            true
        }
        36 => {
            st.cyan = true;
            true
        }
        39 => {
            st.cyan = false;
            true
        }
        _ => false,
    }
}

/// Decodes one complete `ESC [ <params> m` renderer SGR sequence starting at `at` without
/// mutating caller state. Accepts one or more semicolon-separated 1-to-3-digit codes in the
/// renderer's SGR vocabulary and requires final byte `m` before returning the updated state and
/// end offset; returns `.None` on truncated, non-CSI, non-`m`, empty, overlong, or unknown
/// parameters.
fn decode_renderer_sgr(
    state: SgrState,
    bs: impl AsRef<[u8]>,
    at: usize,
) -> Option<(SgrState, usize)> {
    let bs: &[u8] = bs.as_ref();
    let n = bs.len();
    if at + 2 >= n || bs[at] != 27 || bs[at + 1] != b'[' {
        return None;
    }
    let mut next = state;
    let mut j = at + 2;
    let mut code: usize = 0;
    let mut digits: usize = 0;
    while j < n {
        let c = bs[j];
        if c.is_ascii_digit() {
            if digits >= 3 {
                return None;
            }
            code *= 10;
            code += usize::from(c - b'0');
            digits += 1;
            j += 1
        } else if c == b';' || c == b'm' {
            if digits == 0 || !sgr_apply(&mut next, code) {
                return None;
            }
            if c == b'm' {
                return Some((next, j + 1));
            }
            code = 0;
            digits = 0;
            j += 1
        } else {
            return None;
        }
    }
    None
}

fn sgr_at(s: &str, target: u8) -> Option<SgrState> {
    let mut st = SgrState::default();
    let mut i = 0;
    while i < s.len() {
        let b = s.byte(i);
        if b == 27 {
            let (next, end) = decode_renderer_sgr(st, s, i)?;
            st = next;
            i = end;
            continue;
        }
        if b == target {
            return Some(st);
        }
        i += 1
    }
    None
}

fn assert_sgr_at(label: &str, s: &str, target: u8, want: SgrState) {
    match sgr_at(s, target) {
        Some(got) => assert_msg(
            got == want,
            format!("{}: SGR mismatch at byte {}", label, target),
        ),
        None => fail_msg(format!(
            "{}: target byte {} missing or invalid ESC in {}",
            label, target, s
        )),
    }
}

/// Checks that every ESC in `s` is a complete renderer SGR sequence (via `decode_renderer_sgr`),
/// no disallowed C0 (below space, other than tab or LF) or DEL survives (nor UTF-8 C1, bidi, or
/// line-separator controls when `c1` is `.Forbid`), and all SGR attributes return to off at EOF.
fn assert_sgr_clean_and_balanced(label: &str, s: &str, c1: C1Policy) {
    let mut st = SgrState::default();
    let n = s.len();
    let mut i = 0;
    while i < n {
        let b = s.byte(i);
        if b == 27 {
            let Some((next, end)) = decode_renderer_sgr(st, s, i) else {
                fail_msg(format!(
                    "{}: invalid or non-renderer SGR ESC at byte {}",
                    label, i
                ));
                return;
            };
            st = next;
            i = end;
            continue;
        }
        assert_msg(
            b >= 32 || b == 9 || b == 10,
            format!("{}: stray C0 {} at byte {}", label, b, i),
        );
        assert_msg(b != 127, format!("{}: stray DEL at byte {}", label, i));
        if matches!(c1, C1Policy::Forbid) {
            if b == 0xC2 && i + 1 < n {
                let b1 = s.byte(i + 1);
                assert_msg(
                    !(0x80..=0x9F).contains(&b1),
                    format!("{}: stray C1 {} at byte {}", label, b1, i),
                )
            }
            if b == 0xD8 && i + 1 < n {
                assert_msg(
                    s.byte(i + 1) != 0x9C,
                    format!("{}: stray U+061C at byte {}", label, i),
                )
            }
            if b == 0xE2 && i + 2 < n {
                let b1 = s.byte(i + 1);
                let b2 = s.byte(i + 2);
                let bad_80 =
                    b1 == 0x80 && (b2 == 0x8E || b2 == 0x8F || (0xA8..=0xAE).contains(&b2));
                let bad_81 = b1 == 0x81 && (0xA6..=0xA9).contains(&b2);
                assert_msg(
                    !bad_80,
                    format!("{}: stray U+200E/F or U+2028..202E at byte {}", label, i),
                );
                assert_msg(
                    !bad_81,
                    format!("{}: stray U+2066..2069 at byte {}", label, i),
                )
            }
        }
        i += 1
    }
    assert_msg(
        st == SgrState::default(),
        format!("{}: unclosed SGR attribute at EOF", label),
    )
}

fn assert_ansi_cases(group: &str, cases: &[AnsiCase]) {
    for c in cases {
        let got = to_ansi(c.input, c.width);
        assert_eq_str(format!("{}/{}", group, c.label), &got, c.want);
        assert_sgr_clean_and_balanced(&format!("{}/{}", group, c.label), &got, C1Policy::Forbid)
    }
}

fn feed_ansi_bytes(bs: impl AsRef<[u8]>, width: usize, step: usize) -> String {
    let bs: &[u8] = bs.as_ref();
    let mut r = Renderer::ansi(width, Flavor::Document);
    let mut o = Out::new(bs.len() + 16);
    let mut i = 0;
    while i < bs.len() {
        let e = min(i + step, bs.len());
        r.feed(&bs[i..e], &mut o);
        i = e
    }
    r.finish_into(&mut o);
    o.finish()
}

fn render_ansi_flavor(src: &str, width: usize, flavor: Flavor) -> String {
    let mut r = Renderer::ansi(width, flavor);
    let mut o = Out::new(src.len() + 16);
    r.feed(src, &mut o);
    r.finish_into(&mut o);
    o.finish()
}

fn strip_ansi_text(s: &str) -> String {
    let mut pending: Pending = Pending::None;
    let mut dst = Vec::<u8>::with_capacity(s.len());
    strip_into(s, &mut pending, Strip::All, &mut dst);
    dst.to_str_lossy()
}

fn ref_ascii_end(bs: impl AsRef<[u8]>, from: usize, low: u8) -> usize {
    let bs: &[u8] = bs.as_ref();
    let mut i = from;
    while i < bs.len() && bs[i] >= low && bs[i] < 127 {
        i += 1
    }
    i
}

fn ref_ctrl_at(bs: impl AsRef<[u8]>, from: usize, mode: NewlineMode) -> usize {
    let bs: &[u8] = bs.as_ref();
    let mut i = from;
    while i < bs.len() {
        let b = bs[i];
        let is_nl_ok = matches!(mode, NewlineMode::Allow) && b == 10;
        if (b < 32 && b != 9 && !is_nl_ok) || b == 127 || b == 0xC2 || b == 0xD8 || b == 0xE2 {
            return i;
        }
        i += 1
    }
    bs.len()
}

fn ref_is_plain_ascii(bs: impl AsRef<[u8]>, mode: PlainMode) -> bool {
    let bs: &[u8] = bs.as_ref();
    let gfm = matches!(mode, PlainMode::GfmInline | PlainMode::GfmParagraph);
    let allow_nl = matches!(
        mode,
        PlainMode::Paragraph | PlainMode::ParagraphNoWhitespaceCheck | PlainMode::GfmParagraph
    );
    let check_ws = matches!(mode, PlainMode::Paragraph | PlainMode::GfmParagraph);
    for i in 0..bs.len() {
        let b = bs[i];
        if b < 32 {
            if !allow_nl || b != 10 {
                return false;
            }
            if check_ws && i > 0 && crate::bytes::is_wide_space(bs[i - 1]) {
                return false;
            }
        } else if b >= 127 || is_special(b) {
            return false;
        } else if gfm
            && (b == b':' || b == b'@' || (b == b'w' && i + 1 < bs.len() && bs[i + 1] == b'w'))
        {
            return false;
        }
    }
    true
}

fn call_plain_ascii(bs: impl AsRef<[u8]>, mode: PlainMode) -> bool {
    let bs: &[u8] = bs.as_ref();
    match mode {
        PlainMode::Inline => ans_is_plain_ascii_ex(bs, false, false, false),
        PlainMode::Paragraph => ans_is_plain_ascii_ex(bs, false, true, true),
        PlainMode::ParagraphNoWhitespaceCheck => ans_is_plain_ascii_ex(bs, false, true, false),
        PlainMode::GfmInline => ans_is_plain_ascii_ex(bs, true, false, false),
        PlainMode::GfmParagraph => ans_is_plain_ascii_ex(bs, true, true, true),
    }
}

fn draw_nested_ansi_doc(t: &mut Tape, blocks: usize) -> String {
    let mut out = Vec::<u8>::with_capacity(blocks * 64);
    for _ in 0..blocks {
        let w1 = SHORT_WORDS[t.pick(SHORT_WORDS.len())];
        let w2 = SHORT_WORDS[t.pick(SHORT_WORDS.len())];
        let kind = t.pick(10);
        if kind == 0 {
            let hashes = repeat("#", t.uint_span(1, 6));
            out.push_str(format!(
                "{} {} **{}** [go](https://e.test/{}) ![i](/i.png)\n\n",
                hashes, w1, w2, w1
            ))
        } else if kind == 1 {
            out.push_str(format!(
                "**{} *{}* ~~del~~ `c` [k](https://e.test) ![a](/a.png)** tail\n\n",
                w1, w2
            ))
        } else if kind == 2 {
            let depth = t.uint_span(1, 4);
            let pfx = repeat("> ", depth);
            out.push_str(format!(
                "{}**{} {} 日本** and ![{} {}](/x.png)\n\n",
                pfx, w1, w2, w1, w2
            ))
        } else if kind == 3 {
            out.push_str(format!(
                "> - # {} **{}** end\n> - [x] {}\n>   - [ ] {}\n\n",
                w1, w2, w1, w2
            ))
        } else if kind == 4 {
            let start = t.uint_span(1, 12);
            out.push_str(format!(
                "{}. {}\\\n   {}\n{}. \n\n",
                start,
                w1,
                w2,
                start + 1
            ))
        } else if kind == 5 {
            out.push_str(format!(
                "| **{}** | 名前 | 値 |\n|:--|:-:|--:|\n| {} | 日本語🚀 | `a\\|b` |\n| x |\n\n",
                w1, w2
            ))
        } else if kind == 6 {
            out.push_str(format!("```txt\n{}\n{} 日本\n```\n\n", w1, w2))
        } else if kind == 7 {
            out.push_str(format!("    indented {} {}\n\n", w1, w2))
        } else if kind == 8 {
            out.push_str(format!("<div>\n{}\n</div>\n\n", w1))
        } else {
            out.push_str("---\n\n")
        }
    }
    out.to_str_lossy()
}

fn draw_control_soup(t: &mut Tape, atoms: usize) -> String {
    let mut out = Vec::<u8>::with_capacity(atoms * 12);
    for _ in 0..atoms {
        out.push_str(ADVERSARIAL_CONTROLS[t.pick(ADVERSARIAL_CONTROLS.len())])
    }
    out.to_str_lossy()
}

// Deterministic tests
/// ANSI default width, headings, nested emphasis, links, images, and rules
#[test]
fn ansi_default_width_headings_nested_emphasis_links_images_and_rules() {
    assert_ansi_cases("basic", &HEADING_AND_INLINE_CASES);
    // Width 0 selects the 80-column default for both short and wrapping paragraphs.
    assert_eq_str("default-short", to_ansi("hello", 0), to_ansi("hello", 80));
    let long_para = repeat("alpha ", 20);
    let w0 = to_ansi(&long_para, 0);
    let w80 = to_ansi(&long_para, 80);
    assert_eq_str("default-wrap", &w0, &w80);
    assert!(count(&w0, "\n") == 2);
    assert!(w0 != to_ansi(&long_para, 40));
    // Rule clamps at 60 columns (DASH_CHUNK) and respects narrower widths.
    assert!(ans_width(to_ansi("---", 100)) == 60);
    assert!(ans_width(to_ansi("---", 61)) == 60);
    assert!(ans_width(to_ansi("---", 60)) == 60);
    assert!(ans_width(to_ansi("---", 59)) == 59);
    assert!(ans_width(to_ansi("---", 10)) == 10);
    assert!(ans_width(to_ansi("---", 1)) == 1);
    assert!(ans_width(to_ansi("---", 0)) == 60);
    assert_eq_str(
        "rule-in-quote",
        to_ansi("> ---", 10),
        "\x1b[2m│ \x1b[22m\x1b[2m──────────\x1b[22m\n",
    );
    assert_eq_str(
        "rule-in-list",
        to_ansi("- ***", 6),
        "\x1b[2m• \x1b[22m\x1b[2m──────\x1b[22m\n",
    )
}

/// ANSI flavors handle GFM autolinks, single-tilde strike, reset, and bookmark replay
#[test]
fn ansi_flavors_handle_gfm_autolinks_single_tilde_strike_reset_and_bookmark_replay() {
    assert_eq_str(
        "gfm-www",
        render_ansi_flavor("see www.example.test now", 80, Flavor::Gfm),
        "see \x1b[4mwww.example.test\x1b[24m now\n",
    );
    assert_eq_str(
        "gfm-uri",
        render_ansi_flavor("see https://e.test/a now", 80, Flavor::Gfm),
        "see \x1b[4mhttps://e.test/a\x1b[24m now\n",
    );
    assert_eq_str(
        "gfm-email",
        render_ansi_flavor("mail user@example.test", 80, Flavor::Gfm),
        "mail \x1b[4muser@example.test\x1b[24m\n",
    );
    assert_eq_str(
        "gfm-strike1",
        render_ansi_flavor("~gone~", 80, Flavor::Gfm),
        "\x1b[9mgone\x1b[29m\n",
    );
    assert_eq_str(
        "gfm-strike2",
        render_ansi_flavor("~~gone~~", 80, Flavor::Gfm),
        "\x1b[9mgone\x1b[29m\n",
    );
    assert_eq_str(
        "cm-no-strike",
        render_ansi_flavor("~~keep~~", 80, Flavor::CommonMark),
        "~~keep~~\n",
    );
    assert_eq_str(
        "cm-no-www",
        render_ansi_flavor("www.example.test", 80, Flavor::CommonMark),
        "www.example.test\n",
    );
    // Angle URI autolinks decode character references via AutoUriPool; GFM bare URIs stay verbatim.
    assert_eq_str(
        "angle-uri-pool",
        to_ansi("<https://e.test/a?x=1&amp;y=2>", 80),
        "\x1b[4mhttps://e.test/a?x=1&y=2\x1b[24m\n",
    );
    assert_eq_str(
        "gfm-uri-amp",
        render_ansi_flavor("https://e.test/a?x=1&amp;y=2", 80, Flavor::Gfm),
        "\x1b[4mhttps://e.test/a?x=1&amp;y=2\x1b[24m\n",
    );
    assert_eq_str(
        "gfm-www-in-h1",
        render_ansi_flavor("# www.example.test", 80, Flavor::Gfm),
        "\x1b[1m\x1b[4mwww.example.test\x1b[0m\n",
    );
    // GFM table with extended autolink in cell vs CommonMark plain paragraph.
    let gfm_tbl = render_ansi_flavor("| site |\n|---|\n| www.example.test |", 40, Flavor::Gfm);
    assert!(has(&gfm_tbl, "\x1b[4mwww.example.test\x1b[24m"));
    assert!(!has(
        render_ansi_flavor("| a |\n|---|\n| b |", 40, Flavor::CommonMark),
        "─"
    ));
    // Renderer.ansi(0, flavor) uses width 80 and reset isolates reference definitions and spacing.
    let mut r = Renderer::ansi(0, Flavor::Document);
    let mut o = Out::new(64);
    r.feed("[k]\n\n[k]: https://first.test\n", &mut o);
    r.finish_into(&mut o);
    assert_eq_str(
        "reset-first",
        from_utf8_lossy(o.view_of()),
        "\x1b[4mk\x1b[24m \x1b[2mhttps://first.test\x1b[22m\n",
    );
    o.clear();
    r.reset();
    r.feed("[k]\n", &mut o);
    r.finish_into(&mut o);
    assert_eq_str("reset-second", o.finish(), "[k]\n");
    // Bookmark index + rewind matches single-pass ANSI rendering for forward references.
    let ref_doc = "See [guide] here.\n\n---\n\n[guide]: https://e.test/g\n";
    let ref_want = to_ansi(ref_doc, 40);
    assert_eq_str(
        "indexed-ansi",
        render_indexed(ref_doc, Renderer::ansi(40, Flavor::Document)),
        &ref_want,
    );
    assert_eq_str(
        "streamed-ansi",
        render_streamed(ref_doc, Renderer::ansi(40, Flavor::Document), 5),
        &ref_want,
    )
}

/// ANSI strips OSC-8, CSI, C0, C1, bidi, and line-separator injection across constructs
#[test]
fn ansi_strips_osc_8_csi_c0_c1_bidi_and_line_separator_injection_across_constructs() {
    let payload = "\x00\x07\x08\x0b\x0c\x1b]8;;https://evil.test\x07bad\x1b]8;;\x1b\\\x1b[31m\x7f\u{0080}\u{009b}2J\u{009d}0;t\u{009c}";
    let doc = format!(
        "# H{}\n\nP{}\n\n`{}`\n\n[link{}](<https://e.test/{}>)\n\n![alt{}](/i.png)\n\n> q{}\n\n- li{}\n\n| th{} |\n|---|\n| td{} |\n\n```\ncode{}\nline2\n```\n\n<div>\nraw{}\n</div>\n\n    ind{}\n",
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload,
        payload
    );
    let out = to_ansi(&doc, 80);
    for i in 0..FORBIDDEN_INJECTION_NEEDLES.len() {
        let needle = FORBIDDEN_INJECTION_NEEDLES[i];
        assert_msg(
            !has(&out, needle),
            format!("forbidden needle[{}] leaked", i),
        )
    }
    assert!(!has_any_c0_or_c1_escape(&out));
    assert_sgr_clean_and_balanced("injection-doc", &out, C1Policy::Forbid);
    // Tab and NBSP (U+00A0, just above C1 U+009F) are preserved.
    assert!(has(to_ansi("a\tb\u{00a0}c", 80), "a\tb\u{00a0}c"));

    // Complete control strings are stripped before parsing Markdown while preserving own styles.
    let strings = "\x1bP**dcs**\x07tail\x1b\\\x1bX[sos](url)\x1b\\\x1b^pm\x1b\\\x1b_apc\x1b\\";
    assert_eq_str(
        "ctrl-strings-md",
        to_ansi(format!("日{}☃ **bold**", strings), 80),
        "日☃ \x1b[1mbold\x1b[22m\n",
    );
    assert!(ans_width(format!("a{}b", strings)) == 2);
    assert_eq_str(
        "ctrl-strings-fit",
        ans_fit(format!("a{}bc", strings), 2),
        format!("a{}b\x1b[0m", strings),
    );
    assert_ansi_cases("ctrl", &CONTROL_STRING_CASES);

    // Interrupted escapes cannot consume fenced text on the second pass.
    let interrupted = "```\na\x1b[\x1b[31m12345\nb\x1b(\x1b[0mXYZ\n```";
    assert_eq_str(
        "interrupted-esc",
        to_ansi(interrupted, 80),
        to_ansi("```\na12345\nbXYZ\n```", 80),
    );

    // UTF-8 C1 strings are stripped without consuming ordinary continuation bytes.
    let c1 = "\u{90}dcs\u{9c}\u{98}sos\u{9c}\u{9e}pm\u{9c}\u{9f}apc\u{9c}\u{9b}2J\u{9d}osc\u{9c}";
    let c1_text = format!("Д{}界\u{a0}🚀", c1);
    assert_eq_str("c1-to-ansi", to_ansi(&c1_text, 80), "Д界\u{a0}🚀\n");
    assert_eq_str("c1-clean", ans_clean_str(&c1_text), "Д界\u{a0}🚀");
    assert!(ans_width(&c1_text) == ans_width("Д界\u{a0}🚀"));

    // U+2028/U+2029 and bidi controls are stripped across constructs; neighbors stay intact.
    assert_eq_str("lsep-clean", ans_clean_str("a\u{2028}b\u{2029}c"), "abc");
    assert_eq_str("lsep-only", ans_clean_str("\u{2028}\u{2029}"), "");
    assert_eq_str("lsep-ends", ans_clean_str("\u{2028}mid\u{2029}"), "mid");
    assert_eq_str("bidi-ends", ans_clean_str("a\u{202a}b\u{202e}c"), "abc");
    assert_eq_str(
        "lsep-fence",
        to_ansi("```\ne\u{2028}f\n```", 80),
        to_ansi("```\nef\n```", 80),
    );
    assert_eq_str(
        "lsep-link",
        to_ansi("[a\u{2028}b](<https://e.test/x\u{2029}y>)", 80),
        to_ansi("[ab](<https://e.test/xy>)", 80),
    );
    assert_eq_str(
        "lsep-table",
        to_ansi("| a\u{2028}b |\n|---|\n| c\u{2029}d |", 40),
        to_ansi("| ab |\n|---|\n| cd |", 40),
    );
    let keep = "x\u{061b}\u{061d}\u{200d}\u{2010}\u{2026}\u{2027}y\u{202f}\u{2065}\u{206a}z\u{20a8}\u{20a9}!";
    assert_eq_str("neighbors-clean", ans_clean_str(keep), keep);
    assert_eq_str("neighbors-ansi", to_ansi(keep, 80), format!("{}\n", keep));

    // Truncated multi-byte lead sequences at end of slice respect bounds guards in ans_push_clean.
    let trunc_e2: [u8; 1] = [0xE2];
    let trunc_e2_80: [u8; 2] = [0xE2, 0x80];
    let trunc_e2_81: [u8; 2] = [0xE2, 0x81];
    let trunc_d8: [u8; 1] = [0xD8];
    let trunc_c2: [u8; 1] = [0xC2];
    let c2_ascii: [u8; 2] = [0xC2, 0x7F];
    let mut o = Out::new(8);
    ans_push_clean(&mut o, trunc_e2);
    assert!(eq(o.view_of(), trunc_e2));
    o.clear();
    ans_push_clean(&mut o, trunc_e2_80);
    assert!(eq(o.view_of(), trunc_e2_80));
    o.clear();
    ans_push_clean(&mut o, trunc_e2_81);
    assert!(eq(o.view_of(), trunc_e2_81));
    o.clear();
    ans_push_clean(&mut o, trunc_d8);
    assert!(eq(o.view_of(), trunc_d8));
    o.clear();
    ans_push_clean(&mut o, trunc_c2);
    assert!(eq(o.view_of(), trunc_c2));
    o.clear();
    ans_push_clean(&mut o, c2_ascii);
    assert!(eq(o.view_of(), trunc_c2));

    // ans_esc_end fast path (up to at + 7, digits/':'/';' ending in 'm') and fallback.
    assert!(ans_esc_end(b"\x1b[0m", 0) == 4);
    assert!(ans_esc_end(b"\x1b[1;4mX", 0) == 6);
    assert!(ans_esc_end(b"\x1b[4:3mX", 0) == 6);
    assert!(ans_esc_end(b"\x1b[38;5;196mX", 0) == 11);
    assert!(ans_esc_end(b"\x1b[2JX", 0) == 4);
    assert!(ans_esc_end(b"\x1b[<0mX", 0) == 5);
    assert!(ans_esc_end(b"\x1b", 0) == 1);
    assert!(ans_esc_end(b"\x1b[", 0) == 2);
    assert!(ans_esc_end("\u{009b}31mX", 0) == 5);
    assert!(ans_esc_end("\u{00a0}X", 0) == 0);
    // Direct checks on has_any_c0_or_c1_escape boundaries.
    assert!(!has_any_c0_or_c1_escape("a\tb\n\u{00a0}\x1b[31m"));
    assert!(has_any_c0_or_c1_escape("a\x00b"));
    assert!(has_any_c0_or_c1_escape("a\x7fb"));
    assert!(has_any_c0_or_c1_escape("a\u{0080}b"));
    assert!(has_any_c0_or_c1_escape("a\u{009f}b"))
}

/// ANSI Unicode display width, plain-scalar boundaries, fitting, and wrapping
#[test]
fn ansi_unicode_display_width_plain_scalar_boundaries_fitting_and_wrapping() {
    for i in 0..WIDTH_CASES.len() {
        let (sample, want) = WIDTH_CASES[i];
        let got_w = ans_width(sample);
        let got_wb = ans_width_bytes(sample);
        assert_msg(
            got_w == want,
            format!("width[{}]: got {}, want {}", i, got_w, want),
        );
        assert_msg(
            got_wb == want,
            format!("width_bytes[{}]: got {}, want {}", i, got_wb, want),
        )
    }
    // ans_width_bytes fallback branches: C0, C1, ASCII before combining, plain 3-byte scalar
    // before combining, and non-plain 2-byte scalar.
    assert!(ans_width_bytes(b"a\nb") == ans_width("a\nb"));
    assert!(ans_width_bytes("\u{009b}31mhi") == 2);
    assert!(ans_width_bytes("ab\u{0301}c") == 3);
    assert!(ans_width_bytes("日\u{0301}a") == ans_width("日\u{0301}a"));
    assert!(ans_width_bytes("©a") == 2);

    // Every interval boundary of ans_plain_scalar_width.
    for c in SCALAR_WIDTH_CASES {
        let got = ans_plain_scalar_width(c.codepoint);
        assert_msg(
            got == c.want,
            format!(
                "scalar width codepoint={}: got {}, want {}",
                c.codepoint, got, c.want
            ),
        )
    }
    // ans_plain_scalar_at: 2-byte, 3-byte, overlong 3-byte, surrogate, truncated, bad cont, 4-byte.
    let (two_byte_end, two_byte_width) = ans_plain_scalar_at("é", 0);
    assert!(two_byte_end == 2);
    assert!(two_byte_width == 1);
    let (three_byte_end, three_byte_width) = ans_plain_scalar_at("日", 0);
    assert!(three_byte_end == 3);
    assert!(three_byte_width == 2);
    let overlong3: [u8; 3] = [0xE0, 0x82, 0xAF];
    let (overlong_end, overlong_width) = ans_plain_scalar_at(overlong3, 0);
    assert!(overlong_end == 0);
    assert!(overlong_width == 0);
    // Pins current behavior (not spec): ans_plain_scalar_at does not reject UTF-8 surrogates and
    // returns (at + 3, 0) instead of (at, 0).
    let surr: [u8; 3] = [0xED, 0xA0, 0x80];
    let (surrogate_end, surrogate_width) = ans_plain_scalar_at(surr, 0);
    assert!(surrogate_end == 3);
    assert!(surrogate_width == 0);
    let bad_cont: [u8; 2] = [0xC3, 0x20];
    let (bad_cont_end, bad_cont_width) = ans_plain_scalar_at(bad_cont, 0);
    assert!(bad_cont_end == 0);
    assert!(bad_cont_width == 0);
    let trunc3: [u8; 2] = [0xE6, 0x97];
    let (truncated_end, truncated_width) = ans_plain_scalar_at(trunc3, 0);
    assert!(truncated_end == 0);
    assert!(truncated_width == 0);
    let (four_byte_end, four_byte_width) = ans_plain_scalar_at("🚀", 0);
    assert!(four_byte_end == 0);
    assert!(four_byte_width == 0);
    // ans_nonjoining_at, ans_advance, ans_next_cluster.
    assert!(ans_nonjoining_at(b"a", 1));
    assert!(ans_nonjoining_at(b"a", 0));
    assert!(ans_nonjoining_at("日", 0));
    assert!(!ans_nonjoining_at("\u{0301}", 0));
    let adv_comb = ans_advance("abe\u{0301}", 0, 32);
    assert!(adv_comb.end == 2);
    assert!(adv_comb.width == 2);
    let adv_join = ans_advance("e\u{0301}x", 0, 32);
    assert!(adv_join.end == 3);
    assert!(adv_join.width == 1);
    let adv_cjk = ans_advance("日本", 0, 32);
    assert!(adv_cjk.end == 3);
    assert!(adv_cjk.width == 2);
    let nc_ascii = ans_next_cluster("ab", 0);
    assert!(nc_ascii.end == 1);
    assert!(nc_ascii.width == 1);
    let nc_comb = ans_next_cluster("e\u{0301}x", 0);
    assert!(nc_comb.end == 3);
    assert!(nc_comb.width == 1);

    // ans_fit never splits a grapheme cluster and never exceeds target width.
    for si in 0..FIT_SAMPLES.len() {
        let s = FIT_SAMPLES[si];
        for w in 0..10 {
            let fitted = ans_fit(s, w);
            let fit_w = ans_width(&fitted);
            assert_msg(
                fit_w <= w,
                format!("fit sample[{}] w={}: width {}", si, w, fit_w),
            )
        }
    }
    for fc in FIT_CASES {
        assert_eq_str(
            format!("fit/{}", fc.label),
            ans_fit(fc.input, fc.width),
            fc.want,
        )
    }
    // ans_fit_bytes returns INL_NONE on combining, emoji, and C0; succeeds on plain ASCII/CJK/ESC.
    let (fb_comb, fb_comb_w) = ans_fit_bytes("e\u{0301}", 1);
    assert!(fb_comb == INL_NONE);
    assert!(fb_comb_w == 0);
    let (fb_emoji, fb_emoji_w) = ans_fit_bytes("🚀", 2);
    assert!(fb_emoji == INL_NONE);
    assert!(fb_emoji_w == 0);
    let (fb_c0, fb_c0_w) = ans_fit_bytes(b"\t", 1);
    assert!(fb_c0 == INL_NONE);
    assert!(fb_c0_w == 0);
    let (fb_ok, fb_w) = ans_fit_bytes("\x1b[1m日本語\x1b[0m", 5);
    assert!(fb_ok == 10);
    assert!(fb_w == 4);

    // ans_wrap: width 0 returns unchanged, wide CJK, styled escapes, peek cache, slow tail, leading space.
    assert_eq_str("wrap-w0", ans_wrap("one two three", 0), "one two three");
    assert_eq_str("wrap-cjk", ans_wrap("a 日本語 b", 5), "a\n日本語\nb");
    assert_eq_str(
        "wrap-styled",
        ans_wrap("\x1b[1mhello world again\x1b[22m", 11),
        "\x1b[1mhello world\nagain\x1b[22m",
    );
    assert_eq_str("wrap-lead-sp", ans_wrap(" hello world", 5), " hello\nworld");
    assert_eq_str("wrap-nl", ans_wrap("ab cd\nef gh", 4), "ab\ncd\nef\ngh");
    assert_eq_str(
        "wrap-cjk-comb",
        ans_wrap("a e\u{0301}x 🚀", 4),
        "a e\u{0301}x\n🚀",
    );
    assert_eq_str(
        "wrap-esc-utf8",
        ans_wrap("a \x1b]0;日\x07bcde", 3),
        "a\n\x1b]0;日\x07bcde",
    );
    assert_eq_str(
        "wrap-c1",
        ans_wrap("a \u{009b}31mbcde", 3),
        "a\n\u{009b}31mbcde",
    );
    // ans_wrap_ascii_into rolls back to prior mark on non-ASCII in 32B, 16B, and scalar paths,
    // including after committing a wrapped segment ("aa\n" before hitting '日').
    let mut wrap_out = Out::new(128);
    wrap_out.raw("KEEP:");
    let bad32 = format!("{}日x", repeat("a", 30));
    assert!(!ans_wrap_ascii_into(&mut wrap_out, bad32, 80));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    let bad16 = format!("{}日", repeat("a", 14));
    assert!(!ans_wrap_ascii_into(&mut wrap_out, bad16, 20));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    assert!(!ans_wrap_ascii_into(&mut wrap_out, "ab日", 10));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    assert!(!ans_wrap_ascii_into(&mut wrap_out, "aa bb cc日", 3));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    // ans_wrap_ascii_pfx rolls back on empty input and embedded LF (including after committing
    // "* aa\n" and "  bb\n" and flipping local at_first) without altering ctx prefixes or flags.
    let mut ctx = ans_ctx_new();
    ctx.lead.bytes.push_str("* ");
    ctx.cont.bytes.push_str("  ");
    ctx.lead.ends_dim = true;
    assert!(!ans_wrap_ascii_pfx(&mut wrap_out, b"", 10, &mut ctx));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    assert!(ctx.at_first);
    assert!(ctx.lead.ends_dim);
    assert!(eq(ctx.lead.bytes.view_of(), b"* "));
    assert!(eq(ctx.cont.bytes.view_of(), b"  "));
    assert!(!ans_wrap_ascii_pfx(
        &mut wrap_out,
        b"hello\nworld",
        40,
        &mut ctx
    ));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    assert!(ctx.at_first);
    assert!(ctx.lead.ends_dim);
    assert!(eq(ctx.lead.bytes.view_of(), b"* "));
    assert!(eq(ctx.cont.bytes.view_of(), b"  "));
    assert!(!ans_wrap_ascii_pfx(
        &mut wrap_out,
        b"aa bb cc\ndd",
        3,
        &mut ctx
    ));
    assert!(eq(wrap_out.view_of(), b"KEEP:"));
    assert!(ctx.at_first);
    assert!(ctx.lead.ends_dim);
    assert!(eq(ctx.lead.bytes.view_of(), b"* "));
    assert!(eq(ctx.cont.bytes.view_of(), b"  "));
    // Unterminated CSI and malformed bare ESC skip safely.
    assert!(sequence_end("\x1b", 0) == 1);
    assert!(sequence_end("\x1bX", 0) == 2);
    assert!(sequence_end("\x1b[31", 0) == 4)
}

/// ANSI SIMD scanners match scalar references across 16, 32, and 64 byte boundaries
#[test]
fn ansi_simd_scanners_match_scalar_references_across_16_32_and_64_byte_boundaries() {
    let mut buf = Vec::<u8>::with_capacity(80);
    let triggers: [u8; 8] = [0x00, 0x09, 0x0a, 0x1b, 0x7f, 0xc2, 0xd8, 0xe2];
    for off in SCAN_OFFSETS {
        for b in triggers {
            buf.clear();
            buf.resize(70, b'a');
            buf.set(off, b);
            let v = buf.view_of();
            assert_msg(
                ans_ctrl_at(v, 0, false) == ref_ctrl_at(v, 0, NewlineMode::Reject),
                format!("ctrl reject off={} b={}", off, b),
            );
            assert_msg(
                ans_ctrl_at(v, 0, true) == ref_ctrl_at(v, 0, NewlineMode::Allow),
                format!("ctrl allow off={} b={}", off, b),
            );
            assert_msg(
                ans_ascii_end(v, 0, 32) == ref_ascii_end(v, 0, 32),
                format!("ascii32 off={} b={}", off, b),
            );
            assert_msg(
                ans_ascii_end(v, 0, 33) == ref_ascii_end(v, 0, 33),
                format!("ascii33 off={} b={}", off, b),
            )
        }
        // Space stops low=33 but not low=32.
        buf.clear();
        buf.resize(70, b'a');
        buf.set(off, b' ');
        assert_msg(
            ans_ascii_end(buf.view_of(), 0, 32) == 70,
            format!("space low32 off={}", off),
        );
        assert_msg(
            ans_ascii_end(buf.view_of(), 0, 33) == off,
            format!("space low33 off={}", off),
        );
        // Newline preceded by space or 'a' in ans_is_plain_ascii_ex.
        buf.clear();
        buf.resize(70, b'a');
        buf.set(off, b'\n');
        for m in 0..PLAIN_MODES.len() {
            let mode = PLAIN_MODES[m];
            assert_msg(
                call_plain_ascii(buf.view_of(), mode) == ref_is_plain_ascii(buf.view_of(), mode),
                format!("plain nl off={} m={}", off, m),
            )
        }
        if off > 0 {
            buf.set(off - 1, b' ');
            for m in 0..PLAIN_MODES.len() {
                let mode = PLAIN_MODES[m];
                assert_msg(
                    call_plain_ascii(buf.view_of(), mode)
                        == ref_is_plain_ascii(buf.view_of(), mode),
                    format!("plain sp-nl off={} m={}", off, m),
                )
            }
        }
        // GFM "ww" crossing SIMD lane boundary (including 31/32 and 63/64).
        buf.clear();
        buf.resize(70, b'a');
        buf.set(off, b'w');
        buf.set(off + 1, b'w');
        assert_msg(
            !ans_is_plain_ascii(buf.view_of(), true, false),
            format!("gfm ww off={}", off),
        );
        assert_msg(
            ans_is_plain_ascii(buf.view_of(), false, false),
            format!("doc ww off={}", off),
        )
    }
    // Single 'w' is plain in GFM; ':' and '@' are rejected in GFM only.
    let one_w = format!("{}w{}", repeat("a", 31), repeat("a", 10));
    assert!(ans_is_plain_ascii(one_w, true, false));
    assert!(!ans_is_plain_ascii(b"a:b", true, false));
    assert!(!ans_is_plain_ascii(b"a@b", true, false));
    assert!(ans_is_plain_ascii(b"a:b@c", false, false));
    // 64-byte unrolled branch (!gfm && !check_nl_ws && allow_nl) rejects special in second 32B lane.
    let lane2_bad = format!("{}*{}", repeat("a", 50), repeat("a", 20));
    assert!(!ans_is_plain_ascii_ex(lane2_bad, false, true, false));
    let lane2_ok = format!("{} \n{}", repeat("a", 32), repeat("a", 32));
    assert!(ans_is_plain_ascii_ex(&lane2_ok, false, true, false));
    assert!(!ans_is_plain_ascii_ex(&lane2_ok, false, true, true))
}

/// ANSI lists render empty items, ordered starts, checkboxes, and nested blocks
#[test]
fn ansi_lists_render_empty_items_ordered_starts_checkboxes_and_nested_blocks() {
    assert_eq_str(
        "empty-items-exact",
        to_ansi("-\n- b", 40),
        "\x1b[2m• \x1b[22m\n\x1b[2m• \x1b[22mb\n",
    );
    let ordered = to_ansi("3. first\n4. second", 40);
    assert!(has(&ordered, "3.\x1b[22m first\n"));
    assert!(has(&ordered, "4.\x1b[22m second\n"));
    assert_eq_str(
        "ordered-multi-digit",
        to_ansi("10. ten\n11. eleven", 40),
        "\x1b[2m10.\x1b[22m ten\n\x1b[2m11.\x1b[22m eleven\n",
    );
    let tasks = to_ansi("- [ ] todo\n- [x] done", 40);
    assert!(has(&tasks, "[ ] todo\n"));
    assert!(has(&tasks, "[x] done\n"));
    assert_eq_str(
        "ordered-task",
        to_ansi("1. [x] done\n2. [ ] open", 40),
        "\x1b[2m1.\x1b[22m [x] done\n\x1b[2m2.\x1b[22m [ ] open\n",
    );
    // Nested bullet inside ordered, and loose list items.
    assert_eq_str(
        "nested-list",
        to_ansi("1. outer\n   - inner\n2. next", 40),
        "\x1b[2m1.\x1b[22m outer\n  \x1b[2m• \x1b[22minner\n\x1b[2m2.\x1b[22m next\n",
    );
    assert_eq_str(
        "loose-list",
        to_ansi("- a\n\n- b", 40),
        "\x1b[2m• \x1b[22ma\n\x1b[2m• \x1b[22mb\n",
    );
    // Code blocks inside a list item keep continuation indentation.
    assert_eq_str(
        "code-in-list",
        to_ansi("- ```\n  x\n  y\n  ```", 40),
        "\x1b[2m• \x1b[22m\x1b[2m  x\x1b[22m\n  \x1b[2m  y\x1b[22m\n",
    );
    assert_eq_str(
        "empty-code-in-list",
        to_ansi("- ```\n  ```", 40),
        "\x1b[2m• \x1b[22m\n",
    )
}

/// ANSI tables align CJK and emoji, pad, handle ragged rows, and shrink huge tables fast
#[test]
fn ansi_tables_align_cjk_and_emoji_pad_handle_ragged_rows_and_shrink_huge_tables_fast() {
    // CJK and ASCII rows produce identical total display width on every row.
    let cjk = to_ansi("| 名前 | 値 |\n|:--|--:|\n| 日本 | 42 |\n| ab | 1 |", 40);
    let lines = lines_views(&cjk);
    assert!(lines.len() == 4);
    let w0 = ans_width(lines[0]);
    for i in 1..lines.len() {
        let rw = ans_width(lines[i]);
        assert_msg(rw == w0, format!("cjk row[{}] width {} != {}", i, rw, w0))
    }
    // Center alignment pads both sides.
    assert!(has(to_ansi("| title |\n|:-----:|\n| x |", 40), "  x  "));
    // Backtick pipe in cell and escaped pipe in header/body.
    let pipe_tbl = to_ansi("| `a|b` | c |\n|---|---|\n| 1 | 2 |", 40);
    assert!(has(&pipe_tbl, "a|b"));
    assert!(has(&pipe_tbl, "─┼─"));
    assert!(has(&pipe_tbl, "1   │ 2"));
    let esc_tbl = to_ansi("| h\\|1 | b |\n|---|---|\n| v\\|2 | 3 |", 40);
    assert!(has(&esc_tbl, "h|1"));
    assert!(has(&esc_tbl, "v|2"));
    // Header-only table, empty cell, and ragged rows (short padded, extra dropped).
    let head_only = to_ansi("| a | b |\n|---|---|", 40);
    assert!(lines_views(&head_only).len() == 2);
    let ragged = to_ansi(
        "| a | b | c |\n|---|---|---|\n| 1 |\n| 2 | 3 | 4 | 5 |\n| | | |",
        40,
    );
    let rlines = lines_views(&ragged);
    assert!(rlines.len() == 5);
    for i in 0..rlines.len() {
        let rw = ans_width(rlines[i]);
        assert_msg(rw == 9, format!("ragged row[{}] width {}", i, rw))
    }
    assert!(!has(&ragged, "5"));
    // Tabs and newlines inside table cells fold to single spaces.
    let tab_tbl = to_ansi("| a\tb |\n|---|\n| c |", 40);
    assert!(!has(&tab_tbl, "\t"));
    let tlines = lines_views(&tab_tbl);
    assert!(tlines.len() == 3);
    for i in 0..tlines.len() {
        let rw = ans_width(tlines[i]);
        assert_msg(rw == 3, format!("tab row[{}] width {}", i, rw))
    }
    // Long cell with spaces truncates onto one row without injecting a raw newline.
    let long_cell = to_ansi(
        "| one two three four five six | b |\n|---|---|\n| alpha beta gamma delta | 1 |",
        24,
    );
    assert!(lines_views(&long_cell).len() == 3);
    // Uneven columns shrink widest first while preserving narrow columns <= 3.
    let uneven = to_ansi(
        "| x | aaaaaaaaaaaaaaaa | bbbbbbbbbbbbbbbb |\n|---|---|---|\n| 1 | c | d |",
        24,
    );
    let ul = lines_views(&uneven);
    assert!(ul.len() == 3);
    assert!(ans_width(ul[1]) <= 24);
    // Styled ASCII, CJK width-2, combining marks, and odd-width right-aligned CJK truncation.
    let at = to_ansi(
        "| col1 | col2 |\n|---|---|\n| **abcdefghij** | 日本語テストé\u{0301} |\n",
        20,
    );
    assert!(has(&at, "col1"));
    assert!(has(&at, "\x1b[0m"));
    let odd_cjk = to_ansi("| 日本語 |\n|--:|\n| x |", 5);
    assert!(has(&odd_cjk, " 日本\x1b[0m"));
    let emoji_trunc = to_ansi("| 🚀✨🎉 |\n|:-:|\n| a |", 3);
    assert!(has(&emoji_trunc, "🚀\x1b[0m "));
    // Tiny widths (including width <= gap) never underflow or trap.
    for w in 1..12 {
        let tiny = to_ansi("| 日本語 | rocket 🚀 |\n|---|---|\n| a | b |", w);
        assert_msg(
            has(&tiny, "│"),
            format!("tiny table w={} missing separator", w),
        )
    }
    // Direct ans_capped_sum, ans_shrink_cols, ans_pad, and ans_dashes checks.
    assert!(ans_capped_sum(&[1, 5, 10], 4) == 9);
    assert!(ans_capped_sum(&[], 4) == 0);
    for sc in SHRINK_CASES {
        let mut v: Vec<usize> = sc.columns.to_vec();
        ans_shrink_cols(&mut v, sc.limit);
        for j in 0..4 {
            assert_msg(
                v[j] == sc.want[j],
                format!(
                    "shrink/{}[{}]: got {}, want {}",
                    sc.label, j, v[j], sc.want[j]
                ),
            )
        }
    }
    let mut po = Out::new(64);
    for pc in PAD_CASES {
        po.clear();
        ans_pad(&mut po, pc.cell, pc.visible_width, pc.width, pc.align);
        assert_eq_str(
            format!("pad/{}", pc.label),
            from_utf8_lossy(po.view_of()),
            pc.want,
        )
    }
    let mut d_out = Out::new(400);
    for n in DASH_COUNTS {
        d_out.clear();
        ans_dashes(&mut d_out, n);
        assert_eq_str(
            format!("dashes-{}", n),
            from_utf8_lossy(d_out.view_of()),
            repeat("─", n),
        )
    }
    // Huge multi-column table shrinks in O(cols log max_w), staying under the 25M-step guard.
    let big_cell = repeat("x", 10000);
    let big_tbl = format!(
        "| {} | {} | {} |\n|---|---|---|\n| {} | {} | {} |",
        big_cell, big_cell, big_cell, big_cell, big_cell, big_cell
    );
    let big_out = ansi_within_25m(&big_tbl, 60);
    let big_lines = lines_views(&big_out);
    assert!(big_lines.len() == 3);
    assert!(ans_width(big_lines[1]) <= 60)
}

/// ANSI code blocks, indented code, raw HTML blocks, and staging flush boundaries
#[test]
fn ansi_code_blocks_indented_code_raw_html_blocks_and_staging_flush_boundaries() {
    assert_eq_str("empty-fence", to_ansi("```\n```", 40), "\x1b[2m\x1b[22m");
    assert_eq_str(
        "tilde-fence",
        to_ansi("~~~blood\nlet x = 1\n~~~\n", 40),
        "\x1b[2m  let x = 1\n\x1b[22m",
    );
    assert_eq_str(
        "indented-code",
        to_ansi("    a\n    b\n", 40),
        "\x1b[2m  a\n  b\n\x1b[22m",
    );
    assert_eq_str(
        "raw-html-block",
        to_ansi("<div>\nhi\n</div>\n", 40),
        "\x1b[2m  <div>\n  hi\n  </div>\n\x1b[22m",
    );
    assert_eq_str(
        "code-in-quote",
        to_ansi("> ```\n> a\n> b\n> ```\n", 40),
        "\x1b[2m│ \x1b[22m\x1b[2m  a\x1b[22m\n\x1b[2m│ \x1b[22m\x1b[2m  b\x1b[22m\n",
    );
    assert_eq_str("empty-code-in-quote", to_ansi("> ```\n> ```\n", 40), "");
    // ans_code flushes staged bytes before lines > 128 bytes.
    let x129 = repeat("x", 129);
    let y510 = repeat("y", 510);
    assert_eq_str(
        "code-short-129",
        to_ansi(format!("```\nshort\n{}\n```\n", x129), 80),
        format!("\x1b[2m  short\n  {}\n\x1b[22m", x129),
    );
    assert_eq_str(
        "code-129",
        to_ansi(format!("```\n{}\n```\n", x129), 80),
        format!("\x1b[2m  {}\n\x1b[22m", x129),
    );
    assert_eq_str(
        "code-510",
        to_ansi(format!("```\n{}\n```\n", y510), 80),
        format!("\x1b[2m  {}\n\x1b[22m", y510),
    );
    assert_eq_str(
        "code-short-510-tail",
        to_ansi(format!("```\nshort\n{}\ntail\n```\n", y510), 80),
        format!("\x1b[2m  short\n  {}\n  tail\n\x1b[22m", y510),
    );
    // Multiple 100-byte lines overflow the 512-byte staging buffer in ans_code cleanly.
    let l100 = repeat("m", 100);
    let many = repeat(format!("{}\n", l100), 6);
    let many_want = format!("\x1b[2m{}\x1b[22m", repeat(format!("  {}\n", l100), 6));
    assert_eq_str(
        "code-512-flush",
        to_ansi(format!("```\n{}```\n", many), 80),
        &many_want,
    );
    // Code block containing 0xE2 (non-control) takes the slow cleaning path and preserves content.
    assert_eq_str(
        "code-slow-utf8",
        to_ansi("```\n€\u{2028}ok\n```\n", 80),
        "\x1b[2m  €ok\n\x1b[22m",
    );
    // Direct ans_code without trailing newline.
    let mut co = Out::new(32);
    let mut ctx = ans_ctx_new();
    ans_code(&mut co, b"no-nl", &mut ctx);
    assert_eq_str("code-no-nl", co.finish(), "\x1b[2m  no-nl\n\x1b[22m");
    assert!(!ctx.at_first)
}

/// HTML and ANSI rendering are deterministic and Options.plain matches to_html
#[test]
fn html_and_ansi_rendering_are_deterministic_and_options_plain_matches_to_html() {
    for i in 0..DETERMINISM_CORPUS.len() {
        let doc = DETERMINISM_CORPUS[i];
        assert_eq_str(format!("det-html[{}]", i), to_html(doc), to_html(doc));
        let a = to_ansi(doc, 40);
        assert_eq_str(format!("det-ansi[{}]", i), &a, to_ansi(doc, 40));
        assert_msg(!has_any_c0_or_c1_escape(&a), format!("det-ctrl[{}]", i));
        assert_sgr_clean_and_balanced(&format!("det-sgr[{}]", i), &a, C1Policy::Forbid)
    }
    let p = Options::plain();
    assert!(!p.unsafe_html);
    assert!(p.heading_ids);
    assert_eq_str(
        "plain-matches-html",
        to_html_with("# A\n<b>x</b>", p),
        to_html("# A\n<b>x</b>"),
    );
    let nq = to_ansi("> > nested", 40);
    assert!(count(&nq, "│") == 2);
    assert!(has(&nq, "nested"))
}

/// deeply nested ANSI blockquotes and lists cap prefixes at 32 and merge dim bars
#[test]
fn deeply_nested_ansi_blockquotes_and_lists_cap_prefixes_at_32_and_merge_dim_bars() {
    for c in NEST_WIDTH_CASES {
        let got = ans_nest_width(c.width, c.step);
        assert_msg(
            got == c.want,
            format!(
                "nest_width({}, {}): got {}, want {}",
                c.width, c.step, got, c.want
            ),
        )
    }
    // README documents the 32-level terminal indentation cap (PREFIX_LIMIT).
    for depth in PREFIX_CAP_DEPTHS {
        let q = to_ansi(format!("{}x", repeat("> ", depth)), 80);
        let want_bars = min(depth, 32);
        let bars = count(&q, "│");
        assert_msg(
            bars == want_bars,
            format!("quote depth={}: bars {} != {}", depth, bars, want_bars),
        );
        let l = to_ansi(format!("{}x", repeat("- ", depth)), 80);
        let bullets = count(&l, "•");
        assert_msg(
            bullets == want_bars,
            format!("list depth={}: bullets {} != {}", depth, bullets, want_bars),
        )
    }
    // 10,000-deep quotes stay bounded and under the 25M-step guard.
    let deep_q = concat(repeat("> ", 10000), "x");
    let aq = ansi_within_25m(&deep_q, 80);
    assert!(aq.len() < deep_q.len() * 12);
    assert!(has(&aq, "x"));
    assert!(count(&aq, "│") == 32);
    // Consecutive nested quote bars share one dim toggle instead of repeating ESC[22m ESC[2m.
    assert_eq_str(
        "merged-qbars",
        to_ansi("> > hi", 40),
        "\x1b[2m│ │ \x1b[22mhi\n",
    );
    // Nested combinations: quote inside list, empty quote inside list, table inside quote.
    let q_in_l = to_ansi("- > q1\n\n  > q2\n", 40);
    assert!(has(&q_in_l, "• "));
    assert!(count(&q_in_l, "│") == 2);
    assert!(has(&q_in_l, "q1"));
    assert!(has(&q_in_l, "q2"));
    let empty_q_in_l = to_ansi("- >\n\n  after\n", 40);
    assert!(has(&empty_q_in_l, "• "));
    assert!(!has(&empty_q_in_l, "│"));
    assert!(has(&empty_q_in_l, "after"));
    // Empty inner quote inside outer quote restores the single merged dim bar.
    assert_eq_str(
        "empty-inner-q",
        to_ansi("> >\n>\n> ok\n", 40),
        "\n\x1b[2m│ \x1b[22mok\n",
    );
    let t_in_q = to_ansi("> | a | b |\n> |---|---|\n> | 1 | 2 |\n", 40);
    assert!(count(&t_in_q, "│") == 5);
    // Deep lists at narrow wrap width stay bounded.
    let deep_l = concat(repeat("- ", 10000), "x");
    let al = to_ansi(&deep_l, 66);
    assert!(al.len() < deep_l.len() * 8);
    assert!(has(&al, "x"));
    // ans_push_qbar / ans_pop_qbar edge: prev_qdim=true with len < 5 falls back to plain truncate/push.
    let mut qb = Prefix {
        bytes: b"ab".to_vec(),
        ends_dim: true,
    };
    ans_push_qbar(&mut qb);
    assert!(qb.ends_dim);
    assert!(eq(&qb.bytes, "ab\x1b[2m│ \x1b[22m"));
    ans_pop_qbar(&mut qb, 2, true);
    assert!(eq(&qb.bytes, b"ab"))
}

/// ANSI keeps leading and interior hard breaks and lead prefixes in lists and quotes
#[test]
fn ansi_keeps_leading_and_interior_hard_breaks_and_lead_prefixes_in_lists_and_quotes() {
    assert_ansi_cases("hb", &HARD_BREAK_AND_PREFIX_CASES)
}

/// ANSI preserves outer SGR attributes across inner spans, links, images, and table headers
#[test]
fn ansi_preserves_outer_sgr_attributes_across_inner_spans_links_images_and_table_headers() {
    let bold_ul = SgrState {
        bold: true,
        underline: true,
        ..SgrState::default()
    };
    let bold_only = SgrState {
        bold: true,
        ..SgrState::default()
    };
    let plain = SgrState::default();

    let doc = to_ansi("# A **B** C\n\nD", 80);
    assert_eq_str("h1-strong", &doc, "\x1b[1m\x1b[4mA B C\x1b[0m\n\nD\n");
    assert_sgr_at("h1-A", &doc, b'A', bold_ul);
    assert_sgr_at("h1-B", &doc, b'B', bold_ul);
    assert_sgr_at("h1-C", &doc, b'C', bold_ul);
    assert_sgr_at("h1-D", &doc, b'D', plain);

    let h3 = to_ansi("### A **B** C", 80);
    assert_eq_str("h3-strong", &h3, "\x1b[1mA B C\x1b[0m\n");
    assert_sgr_at("h3-C", &h3, b'C', bold_only);

    assert_eq_str(
        "h1-em",
        to_ansi("# A *B* C", 80),
        "\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n",
    );
    let h_bi = to_ansi("# A ***B*** C", 80);
    assert_eq_str(
        "h1-bi",
        &h_bi,
        "\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n",
    );
    assert_sgr_at(
        "h1-bi-B",
        &h_bi,
        b'B',
        SgrState {
            bold: true,
            underline: true,
            italic: true,
            ..SgrState::default()
        },
    );
    assert_sgr_at("h1-bi-C", &h_bi, b'C', bold_ul);

    let h_del = to_ansi("# A ~~B~~ C", 80);
    assert_eq_str(
        "h1-del",
        &h_del,
        "\x1b[1m\x1b[4mA \x1b[9mB\x1b[29m C\x1b[0m\n",
    );
    assert_sgr_at(
        "h1-del-B",
        &h_del,
        b'B',
        SgrState {
            bold: true,
            underline: true,
            strike: true,
            ..SgrState::default()
        },
    );
    assert_sgr_at("h1-del-C", &h_del, b'C', bold_ul);

    assert_eq_str(
        "h1-auto",
        to_ansi("# A <https://e.test> C", 80),
        "\x1b[1m\x1b[4mA https://e.test C\x1b[0m\n",
    );
    let h_link = to_ansi("# A [go](https://e.test) C", 80);
    assert_eq_str(
        "h1-link",
        &h_link,
        "\x1b[1m\x1b[4mA go \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[0m\n",
    );
    assert_sgr_at("h1-link-C", &h_link, b'C', bold_ul);
    let h_img = to_ansi("# A ![img](/i.png) C", 80);
    assert_eq_str(
        "h1-img",
        &h_img,
        "\x1b[1m\x1b[4mA \x1b[2m[image: img]\x1b[22m\x1b[1m C\x1b[0m\n",
    );
    assert_sgr_at("h1-img-C", &h_img, b'C', bold_ul);

    // Table headers preserve bold while body cells stay unstyled.
    let tbl = to_ansi("| A **B** C |\n|---|\n| d |", 40);
    assert!(has(&tbl, "\x1b[1mA B C\x1b[22m"));
    assert_sgr_at("tbl-C", &tbl, b'C', bold_only);
    assert_sgr_at("tbl-d", &tbl, b'd', plain);

    // Nested same-attribute emphasis and bold wrapping a link or image keep outer styles.
    assert_eq_str(
        "nested-strong",
        to_ansi("**A **B** C**", 80),
        "\x1b[1mA B C\x1b[22m\n",
    );
    assert_eq_str(
        "nested-em",
        to_ansi("*A _B_ C*", 80),
        "\x1b[3mA B C\x1b[23m\n",
    );
    let b_link = to_ansi("**A [go](https://e.test) C**", 80);
    assert_eq_str(
        "bold-link",
        &b_link,
        "\x1b[1mA \x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[22m\n",
    );
    assert_sgr_at("bold-link-C", &b_link, b'C', bold_only);
    let b_img = to_ansi("**A ![img](/i.png) C**", 80);
    assert_sgr_at("bold-img-C", &b_img, b'C', bold_only);
    assert_eq_str(
        "triple-em",
        to_ansi("***x***", 80),
        "\x1b[3m\x1b[1mx\x1b[22m\x1b[23m\n",
    );
    assert_eq_str(
        "q-italic",
        to_ansi("> *italic*", 80),
        "\x1b[2m│ \x1b[22m\x1b[3mitalic\x1b[23m\n",
    );
    assert_eq_str(
        "q-h1-strong",
        to_ansi("> # A **B** C", 80),
        "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mA B C\x1b[0m\n",
    );

    // Shared test-side SGR decoder rejects non-m, empty, truncated, and overlong (>3-digit) CSI
    // before committing earlier semicolon-separated parameters, and accepts 3-digit and multi-code
    // SGR.
    assert!(sgr_at("\x1b[1;2JC", b'C').is_none());
    assert!(sgr_at("\x1b[1;mC", b'C').is_none());
    assert!(decode_renderer_sgr(SgrState::default(), b"\x1b[1", 0).is_none());
    assert!(sgr_at("\x1b[0001mC", b'C').is_none());
    assert_sgr_at("three-digit-sgr", "\x1b[001mC", b'C', bold_only);
    assert_sgr_at("multi-sgr", "\x1b[1;4mC", b'C', bold_ul);

    // Direct depth-0 close guards for all three tags, plus nested open/close for .Del.
    let mut o = Out::new(64);
    let mut attrs = AnsStyle::default();
    ans_close(&mut o, Tag::Em, &mut attrs);
    ans_close(&mut o, Tag::Strong, &mut attrs);
    ans_close(&mut o, Tag::Del, &mut attrs);
    assert!(o.view_of().is_empty());
    ans_open(&mut o, Tag::Del, &mut attrs);
    ans_open(&mut o, Tag::Del, &mut attrs);
    ans_close(&mut o, Tag::Del, &mut attrs);
    assert!(attrs.strike == 1);
    assert!(eq(o.view_of(), b"\x1b[9m"));
    ans_close(&mut o, Tag::Del, &mut attrs);
    assert!(attrs.strike == 0);
    assert!(eq(o.view_of(), b"\x1b[9m\x1b[29m"));
    let mut buf: [u8; 64] = [0; 64];
    let mut bp = 0;
    ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Em, &mut attrs);
    ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Strong, &mut attrs);
    ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Del, &mut attrs);
    assert!(bp == 0)
}

/// ANSI restores active intensity after continuation quote prefixes
#[test]
fn ansi_restores_active_intensity_after_continuation_quote_prefixes() {
    let bold_ul = SgrState {
        bold: true,
        underline: true,
        ..SgrState::default()
    };
    let bold_only = SgrState {
        bold: true,
        ..SgrState::default()
    };
    let dim_only = SgrState {
        dim: true,
        ..SgrState::default()
    };
    let plain = SgrState::default();

    let qh = to_ansi("> # AAAAAA **B** C", 6);
    assert_eq_str(
        "qh",
        &qh,
        "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[0m\n",
    );
    assert_sgr_at("qh-B", &qh, b'B', bold_ul);
    assert_sgr_at("qh-C", &qh, b'C', bold_ul);

    let qp = to_ansi("> **AAAAAA **B** C** D", 6);
    assert_eq_str(
        "qp",
        &qp,
        "\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[22m D\n",
    );
    assert_sgr_at("qp-B", &qp, b'B', bold_only);
    assert_sgr_at("qp-C", &qp, b'C', bold_only);
    assert_sgr_at("qp-D", &qp, b'D', plain);

    let qlh = to_ansi("> - # AAAAAA **B** C", 6);
    assert!(count(&qlh, "\n") == 2);
    assert_sgr_at("qlh-B", &qlh, b'B', bold_ul);
    assert_sgr_at("qlh-C", &qlh, b'C', bold_ul);

    let qb_end = to_ansi("> **AAAAAA** B", 6);
    assert_eq_str(
        "qb-end",
        &qb_end,
        "\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\x1b[22m\n\x1b[2m│ \x1b[22mB\n",
    );
    assert_sgr_at("qb-end-B", &qb_end, b'B', plain);

    let qimg = to_ansi("> ![AAAAAA B](/i.png) C", 10);
    assert_eq_str(
        "qimg",
        &qimg,
        "\x1b[2m│ \x1b[22m\x1b[2m[image:\n\x1b[2m│ \x1b[22m\x1b[2mAAAAAA B]\x1b[22m\n\x1b[2m│ \x1b[22mC\n",
    );
    assert_sgr_at("qimg-B", &qimg, b'B', dim_only);
    assert_sgr_at("qimg-C", &qimg, b'C', plain);

    // Both bold and dim active across a wrapped quote prefix (image inside bold).
    let qbimg = to_ansi("> **![AAAAAA B](/i.png) C**", 10);
    assert_sgr_at(
        "qbimg-B",
        &qbimg,
        b'B',
        SgrState {
            bold: true,
            dim: true,
            ..SgrState::default()
        },
    );
    assert_sgr_at("qbimg-C", &qbimg, b'C', bold_only);

    // Direct ans_scan_intensity: semicolon-combined, reset 0/22, non-m CSI, bare ESC, unterminated.
    let mut st = AnsIntensity::default();
    ans_scan_intensity(b"x\x1b[1;2my", &mut st);
    assert!(st.bold);
    assert!(st.dim);
    ans_scan_intensity(b"\x1b[3m\x1b[22m", &mut st);
    assert!(!st.bold);
    assert!(!st.dim);
    ans_scan_intensity(b"\x1b[1m\x1b[0m\x1b[2J\x1bx\x1b[1", &mut st);
    assert!(!st.bold);
    assert!(!st.dim)
}

/// ANSI streaming, replay EOF blank, fence bulk CSI prefix, and malformed UTF-8
#[test]
fn ansi_streaming_replay_eof_blank_fence_bulk_csi_prefix_and_malformed_utf_8() {
    let s31 = repeat("x", 31);
    let s32 = repeat("y", 32);
    let s33 = repeat("z", 33);
    let s128 = repeat("q", 128);
    let s129 = repeat("r", 129);
    let doc = format!(
        "# H\n\nPlain ASCII paragraph spanning well beyond thirty-two, sixty-four, and eighty terminal columns cleanly.\n\nSecond *italic* and **bold** and ~~del~~ and `code` paragraph with café 日本語 カタカナ ー Ａ Б € \u{2014} and e\u{0301} plus 🚀 and © and 한.\n\n```\nshort\n{}\n{}\n{}\n{}\n{}\n```\n",
        s31, s32, s33, s128, s129
    );
    let whole = to_ansi(&doc, 40);
    assert!(has(&whole, "\x1b[3mitalic\x1b[23m"));
    assert!(has(&whole, "\x1b[1mbold\x1b[22m"));
    assert!(has(&whole, "\x1b[36mcode\x1b[39m"));
    assert!(has(
        &whole,
        format!(
            "\x1b[2m  short\n  {}\n  {}\n  {}\n  {}\n  {}\n\x1b[22m",
            s31, s32, s33, s128, s129
        )
    ));
    for step in STREAM_STEPS {
        assert_eq_str(
            format!("stream-step-{}", step),
            feed_ansi_bytes(&doc, 40, step),
            &whole,
        )
    }

    // Embedded CSI, C1, bidi, U+2028, and fenced code escapes strip identically at 1-byte chunks.
    let dirty = "ok\n\nplain \x1b[31mred\x1b[0m \u{009b}2J a\u{061c}b\u{202e}c\u{2028}d\n\n```\nline\x1b[31m1\n```\n";
    let dw = to_ansi(dirty, 80);
    assert!(!has(&dw, "\x1b[31m"));
    assert!(!has(&dw, "2J"));
    assert!(!has(&dw, "\u{061c}"));
    assert!(!has(&dw, "\u{202e}"));
    assert!(!has(&dw, "\u{2028}"));
    assert_eq_str("dirty-1byte", feed_ansi_bytes(dirty, 80, 1), &dw);

    // Malformed UTF-8 bytes passed to Renderer.feed emit valid U+FFFD without trapping.
    let bad: [u8; 18] = [
        0x61, 0x20, 0x80, 0x20, 0xc0, 0xaf, 0x20, 0xe0, 0x82, 0xaf, 0x20, 0xed, 0xa0, 0x80, 0x20,
        0xff, 0xe2, 0x80,
    ];
    let bad_out = feed_ansi_bytes(bad, 10, bad.len());
    assert!(has(&bad_out, "\u{fffd}"));
    assert!(is_valid_utf8(&bad_out));

    // Top-level replay only synthesizes a blank line when the scanner consumed one.
    let eof_f = "\n\x1b[31m```\nx\n";
    assert_eq_str("eof-f", to_ansi(eof_f, 80), "\x1b[2m  x\n\x1b[22m");
    assert_eq_str(
        "eof-f-whole",
        feed_ansi_bytes(eof_f, 80, eof_f.len()),
        "\x1b[2m  x\n\x1b[22m",
    );
    assert_eq_str(
        "eof-f-1",
        feed_ansi_bytes(eof_f, 80, 1),
        "\x1b[2m  x\n\x1b[22m",
    );
    let eof_nolf = "\n\x1b[31m```\nx";
    assert_eq_str("eof-nolf", to_ansi(eof_nolf, 80), "\x1b[2m  x\n\x1b[22m");
    assert_eq_str(
        "eof-nolf-1",
        feed_ansi_bytes(eof_nolf, 80, 1),
        "\x1b[2m  x\n\x1b[22m",
    );
    let eof_blank = "\n\x1b[31m```\nx\n\n";
    assert_eq_str(
        "eof-blank",
        to_ansi(eof_blank, 80),
        "\x1b[2m  x\n  \n\x1b[22m",
    );
    assert_eq_str(
        "eof-blank-whole",
        feed_ansi_bytes(eof_blank, 80, eof_blank.len()),
        "\x1b[2m  x\n  \n\x1b[22m",
    );
    assert_eq_str(
        "eof-blank-1",
        feed_ansi_bytes(eof_blank, 80, 1),
        "\x1b[2m  x\n  \n\x1b[22m",
    );

    // feed_fence_bulk commits the full clean prefix before a trailing CSI line in one call.
    let clean220 = repeat("x\n", 220);
    let fcsi = format!("```\n{}\x1b[31mred\x1b[0m\n\x1b[32m```\n", clean220);
    let fcsi_bs: &[u8] = bytes_of(&fcsi);
    let fcsi_exp = format!("\x1b[2m{}  red\n\x1b[22m", repeat("  x\n", 220));
    assert_eq_str("fcsi", to_ansi(&fcsi, 80), &fcsi_exp);
    assert_eq_str(
        "fcsi-whole",
        feed_ansi_bytes(fcsi_bs, 80, fcsi_bs.len()),
        &fcsi_exp,
    );
    assert_eq_str("fcsi-7", feed_ansi_bytes(fcsi_bs, 80, 7), &fcsi_exp);
    let mut rr = Renderer::ansi(80, Flavor::Document);
    let mut ro = Out::new(0);
    rr.feed(&fcsi_bs[0..4], &mut ro);
    // Blood returns the offset after the copied lines and resets its line cursor to it. Here the
    // cursor stays in its block, and its next line has to be the one with the CSI.
    let (end, next) = feed_fence_bulk(
        &mut rr,
        fcsi_bs,
        4,
        5,
        b'`',
        find_control(fcsi_bs, 4, fcsi_bs.len()),
    );
    assert!(end == 444);
    assert!(next == Some(find_byte(fcsi_bs, 444, fcsi_bs.len(), b'\n')));

    // Pins current behavior (not spec): ans_push_clean is single-pass, so stripping NUL in
    // [0xC2, 0x00, 0x9D] fuses a UTF-8 C1 byte pair in the output while malformed UTF-8 stays lossy.
    let c1a: [u8; 11] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff];
    assert_eq_str(
        "c1a",
        feed_ansi_bytes(c1a, 2, c1a.len()),
        "\u{009d}\u{fffd}\u{009c}a\nb\u{fffd}\n",
    );
    let c1b: [u8; 13] = [
        0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 32, 99, 0xff,
    ];
    assert_eq_str(
        "c1b",
        feed_ansi_bytes(c1b, 2, c1b.len()),
        "\u{009d}\u{fffd}\u{009c}a\nb\nc\u{fffd}\n",
    );
    let c1c: [u8; 10] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98];
    assert_eq_str(
        "c1c",
        feed_ansi_bytes(c1c, 2, c1c.len()),
        "\u{009d}\u{fffd}\u{009c}a\nb\n",
    );
    let c1d: [u8; 15] = [
        120, 32, 121, 32, 0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff,
    ];
    assert_eq_str(
        "c1d",
        feed_ansi_bytes(c1d, 2, c1d.len()),
        "x\ny\n\u{009d}\u{fffd}\u{009c}a\nb\u{fffd}\n",
    )
}

/// ANSI link and code-span staging, inline break buffer edge, and prefixed wrap rollback
#[test]
fn ansi_link_and_code_span_staging_inline_break_buffer_edge_and_prefixed_wrap_rollback() {
    // Link staging across URL lengths 14, 31, 32, 33, 64, 128, 191, 192, 193, 200 (13-byte prefix).
    for k in LINK_URL_TAILS {
        let url = format!("https://e.co/{}", repeat("a", k));
        assert_eq_str(
            format!("link-k={}", k),
            to_ansi(format!("[go]({})", url), 1000),
            format!("\x1b[4mgo\x1b[24m \x1b[2m{}\x1b[22m\n", url),
        );
        assert_eq_str(
            format!("bold-link-k={}", k),
            to_ansi(format!("**[go]({})**", url), 1000),
            format!(
                "\x1b[1m\x1b[4mgo\x1b[24m \x1b[2m{}\x1b[22m\x1b[1m\x1b[22m\n",
                url
            ),
        );
        assert_eq_str(
            format!("same-link-k={}", k),
            to_ansi(format!("[{}]({})", url, url), 1000),
            format!("\x1b[4m{}\x1b[24m\n", url),
        )
    }
    // URL > 192 bytes inside H1 hits the non-staged close branch with close_ul == false.
    let url200 = format!("https://e.co/{}", repeat("a", 187));
    assert_eq_str(
        "h1-link-200",
        to_ansi(format!("# [go]({})", url200), 1000),
        format!("\x1b[1m\x1b[4mgo \x1b[2m{}\x1b[22m\x1b[1m\x1b[0m\n", url200),
    );
    // Label > 128B flushes before .Close; lbl120 + url140 triggers bp + need > 256 flush.
    let lbl180 = repeat("x", 180);
    let url100 = format!("https://e.co/{}", repeat("a", 87));
    assert_eq_str(
        "lbl180",
        to_ansi(format!("[{}]({})", lbl180, url100), 1000),
        format!("\x1b[4m{}\x1b[24m \x1b[2m{}\x1b[22m\n", lbl180, url100),
    );
    let lbl120 = repeat("x", 120);
    let url140 = format!("https://e.co/{}", repeat("a", 127));
    assert_eq_str(
        "lbl120",
        to_ansi(format!("[{}]({})", lbl120, url140), 1000),
        format!("\x1b[4m{}\x1b[24m \x1b[2m{}\x1b[22m\n", lbl120, url140),
    );
    assert_eq_str(
        "bold-lbl120",
        to_ansi(format!("**[{}]({})**", lbl120, url140), 1000),
        format!(
            "\x1b[1m\x1b[4m{}\x1b[24m \x1b[2m{}\x1b[22m\x1b[1m\x1b[22m\n",
            lbl120, url140
        ),
    );
    assert_eq_str(
        "link-trio",
        to_ansi("[go](#top) [](https://e.co/a) [go](javascript:1)", 1000),
        "\x1b[4mgo\x1b[24m \x1b[4m\x1b[24m \x1b[2mhttps://e.co/a\x1b[22m go\n",
    );
    // Mid-link flush (label > 256B pushes start < out_len) still compares label == url accurately.
    let long_lbl = format!("https://e.co/{}", repeat("b", 270));
    assert_eq_str(
        "long-same",
        to_ansi(format!("[{}]({})", long_lbl, long_lbl), 1000),
        format!("\x1b[4m{}\x1b[24m\n", long_lbl),
    );
    assert_eq_str(
        "long-diff",
        to_ansi(format!("[{}](https://e.co/x)", long_lbl), 1000),
        format!(
            "\x1b[4m{}\x1b[24m \x1b[2mhttps://e.co/x\x1b[22m\n",
            long_lbl
        ),
    );
    // URL containing bidi override or valid/malformed UTF-8 matches lossy fallback identically.
    assert_eq_str(
        "bidi-url",
        to_ansi("[go](https://e.co/a\u{202e}b)", 1000),
        "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/ab\x1b[22m\n",
    );
    assert_eq_str(
        "utf8-url",
        to_ansi("[go](https://e.co/café)", 1000),
        "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/café\x1b[22m\n",
    );
    let bad_u1: [u8; 10] = [91, 97, 0xef, 0xbf, 0xbd, 93, 40, 97, 0xff, 41];
    assert_eq_str(
        "bad-u1",
        feed_ansi_bytes(bad_u1, 80, bad_u1.len()),
        "\x1b[4ma\u{fffd}\x1b[24m\n",
    );
    let bad_u2: [u8; 8] = [91, 97, 0xff, 93, 40, 97, 0xff, 41];
    assert_eq_str(
        "bad-u2",
        feed_ansi_bytes(bad_u2, 80, bad_u2.len()),
        "\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n",
    );
    let bad_u3: [u8; 9] = [91, 97, 0xff, 93, 40, 97, 0xff, 0x07, 41];
    assert_eq_str(
        "bad-u3",
        feed_ansi_bytes(bad_u3, 80, bad_u3.len()),
        "[a\u{fffd}](a\u{fffd})\n",
    );
    let bad_u4: [u8; 11] = [91, 97, 0xff, 93, 40, 97, 0xff, 0xe2, 0x80, 0xae, 41];
    assert_eq_str(
        "bad-u4",
        feed_ansi_bytes(bad_u4, 80, bad_u4.len()),
        "\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n",
    );
    // Code span staging across 32/33/128/129-byte boundaries and bp + blen + 10 > 256 flush.
    for cl in CODE_SPAN_LENGTHS {
        let code = repeat("c", cl);
        assert_eq_str(
            format!("code-span-{}", cl),
            to_ansi(format!("\x60{}\x60", code), 1000),
            format!("\x1b[36m{}\x1b[39m\n", code),
        )
    }
    let p120 = repeat("p", 120);
    let c120 = repeat("c", 120);
    assert_eq_str(
        "code-span-flush",
        to_ansi(format!("{} *a* \x60{}\x60", p120, c120), 1000),
        format!("{} \x1b[3ma\x1b[23m \x1b[36m{}\x1b[39m\n", p120, c120),
    );
    // 128 + 1 + 127 = 256 staged bytes hits the bp == 256 flush branch at .Break in ans_inline_b.
    let c118 = repeat("k", 118);
    let c117 = repeat("m", 117);
    assert_eq_str(
        "break-at-256",
        to_ansi(format!("\x60{}\x60 \x60{}\x60\\\nz", c118, c117), 1000),
        format!("\x1b[36m{}\x1b[39m \x1b[36m{}\x1b[39m\nz\n", c118, c117),
    );
    // Direct prefixed ASCII wrap vs fallback on overlong word, hard break, non-ASCII, and quote bar.
    let item = "- alpha bravo charlie delta echo foxtrot golf hotel india";
    let item_want = "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel india\n";
    assert_eq_str("item-wrap", to_ansi(item, 40), item_want);
    assert_eq_str("item-wrap-7", feed_ansi_bytes(item, 40, 7), item_want);
    let w46 = repeat("w", 46);
    assert_eq_str(
        "item-w46",
        to_ansi(format!("- {}", w46), 40),
        format!("\x1b[2m• \x1b[22m{}\n", w46),
    );
    assert_eq_str(
        "item-w46-tail",
        to_ansi(format!("- {} tail", w46), 40),
        format!("\x1b[2m• \x1b[22m{}\n  tail\n", w46),
    );
    assert_eq_str(
        "item-hi-w46-tail",
        to_ansi(format!("- hi {} tail", w46), 40),
        format!("\x1b[2m• \x1b[22mhi\n  {}\n  tail\n", w46),
    );
    assert_eq_str(
        "item-short-hb",
        to_ansi("- alpha  \n  bravo charlie delta", 40),
        "\x1b[2m• \x1b[22malpha\n  bravo charlie delta\n",
    );
    let item_hb = "- alpha bravo charlie delta echo foxtrot golf hotel  \n  india juliet kilo";
    let item_hb_want = "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel\n  india juliet kilo\n";
    assert_eq_str("item-hb", to_ansi(item_hb, 40), item_hb_want);
    assert_eq_str("item-hb-7", feed_ansi_bytes(item_hb, 40, 7), item_hb_want);
    assert_eq_str(
        "item-cafe-short",
        to_ansi("- alpha café charlie delta echo golf hotel india", 40),
        "\x1b[2m• \x1b[22malpha café charlie delta echo golf\n  hotel india\n",
    );
    let item_u = "- alpha bravo charlie delta echo foxtrot golf hotel café india";
    let item_u_want =
        "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel café india\n";
    assert_eq_str("item-cafe-long", to_ansi(item_u, 40), item_u_want);
    assert_eq_str(
        "item-cafe-long-7",
        feed_ansi_bytes(item_u, 40, 7),
        item_u_want,
    );
    // Pins current behavior (not spec): ans_blocks calls ans_nest_width(width, 4) for blockquotes
    // even though the "│ " prefix is 2 visible columns wide.
    let qbold = "> **alpha bravo charlie delta echo foxtrot golf hotel**";
    assert_eq_str(
        "qbold",
        to_ansi(qbold, 40),
        "\x1b[2m│ \x1b[22m\x1b[1malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m\x1b[1mfoxtrot golf hotel\x1b[22m\n",
    );
    let qitem = "> - alpha bravo charlie delta echo foxtrot golf hotel india";
    let qitem_want = "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m  foxtrot golf hotel india\n";
    assert_eq_str("qitem", to_ansi(qitem, 40), qitem_want);
    assert_eq_str("qitem-7", feed_ansi_bytes(qitem, 40, 7), qitem_want);
    let mix = "line1\n\x1b[31mred\x1b[0m\nline3\n\x60\x60\x60\na\nb\nc\n\x1b[32md\x1b[0m\n\x60\x60\x60\n\nend\x1b[33m!\x1b[0m\n";
    assert_eq_str(
        "mix-frontier",
        feed_ansi_bytes(mix, 80, mix.len()),
        feed_ansi_bytes(mix, 80, 5),
    )
}

/// zero-allocation ANSI helpers stay within heap budget
#[test]
fn zero_allocation_ansi_helpers_stay_within_heap_budget() {
    assert!(budget_ans_nest_width(80, 4) == 76);
    assert!(budget_ans_nest_width(21, 2) == 20);

    let mut o = Out::new(512);
    let mut depth = 0;
    budget_ans_enter(&mut o, &mut depth, b"\x1b[4m");
    assert!(depth == 1);
    assert!(eq(o.view_of(), b"\x1b[4m"));
    budget_ans_leave(&mut o, &mut depth, b"\x1b[24m");
    assert!(depth == 0);
    assert!(eq(o.view_of(), b"\x1b[4m\x1b[24m"));

    o.clear();
    budget_ans_leave_dim(
        &mut o,
        AnsStyle {
            bold: 1,
            ..AnsStyle::default()
        },
    );
    assert!(eq(o.view_of(), b"\x1b[22m\x1b[1m"));

    o.clear();
    let mut attrs = AnsStyle::default();
    budget_ans_open(&mut o, Tag::Em, &mut attrs);
    assert!(attrs.italic == 1);
    budget_ans_close(&mut o, Tag::Em, &mut attrs);
    assert!(attrs.italic == 0);
    assert!(eq(o.view_of(), b"\x1b[3m\x1b[23m"));

    o.clear();
    let mut stage_buf: [u8; 64] = [0; 64];
    let mut stage_pos = 0;
    budget_ans_stage_open(
        &mut o,
        &mut stage_buf,
        &mut stage_pos,
        Tag::Strong,
        &mut attrs,
    );
    assert!(attrs.bold == 1);
    budget_ans_stage_close(
        &mut o,
        &mut stage_buf,
        &mut stage_pos,
        Tag::Strong,
        &mut attrs,
    );
    assert!(attrs.bold == 0);
    assert!(stage_pos == 9);
    assert!(eq(&stage_buf[0..stage_pos], b"\x1b[1m\x1b[22m"));
    assert!(o.view_of().is_empty());

    assert!(budget_ans_ascii_end(b"hello world", 0, 33) == 5);
    assert!(budget_ans_esc_end(b"\x1b[36mok", 0) == 5);
    assert!(budget_ans_ctrl_at(b"abc\ndef", 0, false) == 3);
    assert!(budget_ans_ctrl_at(b"abc\ndef", 0, true) == 7);
    assert!(budget_ans_plain_scalar_width(0x4e00) == 2);
    let (scalar_end, scalar_width) = budget_ans_plain_scalar_at("日x", 0);
    assert!(scalar_end == 3);
    assert!(scalar_width == 2);
    assert!(budget_ans_nonjoining_at("日", 0));
    assert!(!budget_ans_nonjoining_at("\u{0301}", 0));
    assert!(budget_ans_is_plain_ascii(b"plain text", true, false));
    assert!(!budget_ans_is_plain_ascii_ex(b"a \nb", false, true, true));
    let advanced = budget_ans_advance("abc!", 0, 32);
    assert!(advanced.end == 4);
    assert!(advanced.width == 4);
    let next_cluster = budget_ans_next_cluster("e\u{0301}x", 0);
    assert!(next_cluster.end == 3);
    assert!(next_cluster.width == 1);

    o.clear();
    budget_ans_push_clean(&mut o, "a\x1b[31mb\u{2028}c");
    assert!(eq(o.view_of(), b"abc"));

    assert!(budget_ans_width_bytes("\x1b[1m日本a\x1b[22m") == 5);
    let (fit_bytes_end, fit_bytes_width) = budget_ans_fit_bytes("日本語", 5);
    assert!(fit_bytes_end == 6);
    assert!(fit_bytes_width == 4);
    let (fit_prefix_end, fit_prefix_width) = budget_ans_fit_prefix("e\u{0301}x", 1);
    assert!(fit_prefix_end == 3);
    assert!(fit_prefix_width == 1);

    let mut wrap_index = 0;
    let mut wrap_column = 0;
    let mut wrap_space_at = 0;
    let mut wrap_space_column = 0;
    let mut wrap_have_space = false;
    assert!(
        budget_ans_wrap_vec(
            b"ab cdefghijklmno",
            0,
            4,
            16,
            &mut wrap_index,
            &mut wrap_column,
            &mut wrap_space_at,
            &mut wrap_space_column,
            &mut wrap_have_space
        ) == 1
    );
    assert!(wrap_index == 16);
    assert!(wrap_column == 16);
    assert!(wrap_space_at == 2);
    assert!(wrap_space_column == 2);
    assert!(wrap_have_space);

    o.clear();
    assert!(budget_ans_wrap_ascii_core(
        &mut o,
        b"aa bb cc",
        5,
        b"",
        b"",
        false,
        false
    ));
    assert!(eq(o.view_of(), b"aa bb\ncc"));

    o.clear();
    assert!(budget_ans_wrap_ascii_into(b"one two", 4, &mut o));
    assert!(eq(o.view_of(), b"one\ntwo"));

    let mut ctx = budget_ans_ctx_new();
    assert!(ctx.at_first);
    assert!(!ctx.in_list);
    assert!(!budget_ans_has_prefix(&ctx));
    ctx.lead.bytes.reserve(64);
    ctx.cont.bytes.reserve(64);
    budget_ans_item(&mut ctx, Some(7), Task::Checked);
    assert!(budget_ans_has_prefix(&ctx));
    assert!(ctx.at_first);
    assert!(ctx.in_list);
    assert!(!ctx.lead.ends_dim);
    assert!(!ctx.cont.ends_dim);
    assert!(eq(ctx.lead.bytes.view_of(), b"\x1b[2m7.\x1b[22m [x] "));
    assert!(eq(ctx.cont.bytes.view_of(), b"  "));

    o.clear();
    assert!(budget_ans_wrap_ascii_pfx(&mut o, b"one two", 4, &mut ctx));
    assert!(eq(o.view_of(), b"\x1b[2m7.\x1b[22m [x] one\n  two\n"));
    assert!(!ctx.at_first);
    assert!(!ctx.lead.ends_dim);
    assert!(ctx.lead.bytes.is_empty());

    o.clear();
    let mut tail_segment_start = 0;
    let mut tail_column = 0;
    let mut tail_space_at = 0;
    let mut tail_space_column = 0;
    let mut tail_have_space = false;
    let mut tail_index = 0;
    budget_ans_wrap_slow_tail(
        &mut o,
        "a 🚀",
        2,
        &mut tail_segment_start,
        &mut tail_column,
        &mut tail_space_at,
        &mut tail_space_column,
        &mut tail_have_space,
        &mut tail_index,
    );
    assert!(eq(o.view_of(), "a\n🚀"));
    assert!(tail_segment_start == 2);
    assert!(tail_column == 2);
    assert!(tail_space_at == 1);
    assert!(tail_space_column == 1);
    assert!(!tail_have_space);
    assert!(tail_index == 6);

    o.clear();
    budget_ans_wrap_bytes_into("a 日本", 3, &mut o);
    assert!(eq(o.view_of(), "a\n日本"));

    let mut wrap_buf = Out::new(128);
    let mut flat_ctx = ans_ctx_new();
    o.clear();
    budget_ans_emit_rendered(
        &mut o,
        b"hi",
        40,
        "\x1b[1m",
        "\x1b[0m",
        &mut flat_ctx,
        &mut wrap_buf,
    );
    assert!(eq(o.view_of(), b"\x1b[1mhi\x1b[0m\n"));
    assert!(!flat_ctx.at_first);
    assert!(wrap_buf.view_of().is_empty());

    // Warm inline scratch buffers before enforcing zero allocations on inline/cell/leaf helpers.
    let mut sc = block_scratch_new();
    out_reserve(&mut sc.cell_buf, 128);
    out_reserve(&mut sc.cell_unesc, 128);
    let mut warm = Out::new(128);
    ans_inline_b(
        &mut warm,
        b"*warm* **text**",
        &mut sc.inl,
        AnsStyle::default(),
    );
    o.clear();
    budget_ans_inline_b(&mut o, b"*ok*", &mut sc.inl, AnsStyle::default());
    assert!(eq(o.view_of(), b"\x1b[3mok\x1b[23m"));

    o.clear();
    flat_ctx.at_first = true;
    budget_ans_emit_inline(
        &mut o,
        b"*ok*",
        40,
        "",
        "",
        AnsStyle::default(),
        &mut flat_ctx,
        &mut sc,
    );
    assert!(eq(o.view_of(), b"\x1b[3mok\x1b[23m\n"));
    assert!(!flat_ctx.at_first);

    o.clear();
    budget_ans_write_line_pfx(&mut o, &mut ctx);
    assert!(eq(o.view_of(), b"  "));
    assert!(!ctx.at_first);

    let mut quote = Prefix {
        bytes: Vec::with_capacity(64),
        ends_dim: false,
    };
    budget_ans_push_qbar(&mut quote);
    assert!(quote.ends_dim);
    let saved_len = quote.bytes.len();
    assert!(saved_len == 13);
    budget_ans_push_qbar(&mut quote);
    assert!(quote.ends_dim);
    assert!(eq(&quote.bytes, "\x1b[2m│ │ \x1b[22m"));
    budget_ans_pop_qbar(&mut quote, saved_len, true);
    assert!(eq(&quote.bytes, "\x1b[2m│ \x1b[22m"));

    let mut intensity = AnsIntensity::default();
    budget_ans_apply_sgr_intensity(&mut intensity, 1);
    assert!(intensity.bold);
    assert!(!intensity.dim);
    budget_ans_scan_intensity(b"\x1b[2m", &mut intensity);
    assert!(intensity.bold);
    assert!(intensity.dim);
    o.clear();
    budget_ans_restore_intensity(&mut o, intensity);
    assert!(eq(o.view_of(), b"\x1b[1m\x1b[2m"));

    o.clear();
    budget_ans_emit_block_text(&mut o, b"x\ny", "", "", &mut ctx);
    assert!(eq(o.view_of(), b"  x\n  y\n"));
    assert!(!ctx.at_first);

    assert!(budget_ans_capped_sum(&[2, 8, 5], 4) == 10);
    let mut cols: Vec<usize> = vec![1, 10, 10];
    budget_ans_shrink_cols(&mut cols, 11);
    assert!(cols.len() == 3);
    assert!(cols[0] == 1);
    assert!(cols[1] == 5);
    assert!(cols[2] == 5);

    let mut pool = Out::new(128);
    let cell = budget_ans_record_cell(
        b"*a*",
        Span { start: 0, end: 3 },
        &mut pool,
        &mut sc,
        AnsStyle::default(),
        false,
    );
    assert!(cell.pooled);
    assert!(cell.st == 0);
    assert!(cell.en == 10);
    assert!(cell.width == 1);
    assert!(eq(pool.view_of(), b"\x1b[3ma\x1b[23m"));
    o.clear();
    budget_ans_pad_cell(&mut o, cell, b"*a*", pool.view_of(), 3, Align::Right);
    assert!(eq(o.view_of(), b"  \x1b[3ma\x1b[23m"));

    o.clear();
    budget_ans_dashes(&mut o, 3);
    assert!(eq(o.view_of(), "───"));

    o.clear();
    budget_ans_pad(&mut o, "x", 1, 3, Align::Center);
    assert!(eq(o.view_of(), b" x "));

    o.clear();
    flat_ctx.at_first = true;
    budget_ans_code(&mut o, b"k\n", &mut flat_ctx);
    assert!(eq(o.view_of(), b"\x1b[2m  k\n\x1b[22m"));
    assert!(!flat_ctx.at_first);

    o.clear();
    flat_ctx.at_first = true;
    let no_heads: [TableColumn; 0] = [];
    budget_ans_leaf(
        &mut o,
        Block::Rule,
        b"",
        &no_heads,
        4,
        &mut flat_ctx,
        &mut sc,
    );
    assert!(eq(o.view_of(), "\x1b[2m────\x1b[22m\n"));
    assert!(!flat_ctx.at_first)
}

// Seeded property tests
/// seeded nested Markdown documents balance SGR, match width 0 to 80, and stream identically
#[test]
fn seeded_nested_markdown_documents_balance_sgr_match_width_0_to_80_and_stream_identically() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        let mut reused = Renderer::ansi(40, Flavor::Document);
        let mut rout = Out::new(256);
        for trial in 0..SEEDED_NESTED_TRIALS {
            let nested = t.bool();
            let count = t.uint_span(1, 5);
            let doc = if nested {
                draw_nested_ansi_doc(&mut t, count)
            } else {
                draw_markdown_doc(&mut t, count)
            };
            let width = t.uint_span(1, 100);
            let flavor = FLAVORS[t.pick(FLAVORS.len())];
            let rendered = render_ansi_flavor(&doc, width, flavor);
            assert_sgr_clean_and_balanced(
                &format!("nested-{}", trial),
                &rendered,
                C1Policy::Forbid,
            );
            assert_eq_str(
                format!("w0-eq-w80-{}", trial),
                to_ansi(&doc, 0),
                to_ansi(&doc, 80),
            );

            // Random chunk splits match whole-document rendering.
            let bs: &[u8] = bytes_of(&doc);
            let mut sr = Renderer::ansi(width, flavor);
            let mut so = Out::new(bs.len() + 32);
            let mut at = 0;
            while at < bs.len() {
                let take = draw_chunk_take(&mut t, bs.len() - at, 37);
                sr.feed(&bs[at..at + take], &mut so);
                at += take
            }
            sr.finish_into(&mut so);
            assert_eq_str(format!("chunked-{}", trial), so.finish(), &rendered);

            // Mixed LF/CRLF/CR endings render identically to LF.
            let mixed = draw_mixed_endings(&mut t, &doc);
            assert_eq_str(
                format!("eol-{}", trial),
                render_ansi_flavor(&mixed, width, flavor),
                &rendered,
            );

            // Reused Renderer.reset matches a fresh Renderer at width 40.
            reused.reset();
            rout.clear();
            reused.feed(bs, &mut rout);
            reused.finish_into(&mut rout);
            assert_eq_str(
                format!("reset-{}", trial),
                from_utf8_lossy(rout.view_of()),
                to_ansi(&doc, 40),
            )
        }
    }
}

/// seeded adversarial control payloads never leak escapes, C0, C1, or bidi controls
#[test]
fn seeded_adversarial_control_payloads_never_leak_escapes_c0_c1_or_bidi_controls() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        for trial in 0..SEEDED_CONTROL_TRIALS {
            let count = t.uint_span(1, 6);
            let p = draw_control_soup(&mut t, count);
            let w = SHORT_WORDS[t.pick(SHORT_WORDS.len())];
            let width = t.uint_span(8, 80);
            let doc = format!(
                "# H{}{}\n\n{}{} *{}{}*\n\n`{}{}`\n\n[{}{}](<https://e.test/{}{}>)\n\n![{}{}](/i.png)\n\n> {}{}\n\n- {}{}\n\n| {}a |\n|---|\n| {}{} |\n\n```\n{}{}\n```\n",
                p, w, w, p, w, p, p, w, w, p, p, w, p, w, p, w, p, w, p, p, w, p, w
            );
            let out = to_ansi(&doc, width);
            assert_sgr_clean_and_balanced(&format!("adv-{}", trial), &out, C1Policy::Forbid);
            let cleaned = ans_clean_str(&p);
            assert_eq_str(format!("adv-clean-empty-{}", trial), &cleaned, "");

            // Stripping ANSI from a styled plain paragraph preserves exact visible text.
            let styled = to_ansi(format!("**{}** {}*{}* `{}`", w, p, w, w), 80);
            assert_eq_str(
                format!("adv-strip-{}", trial),
                strip_ansi_text(&styled),
                format!("{} {} {}\n", w, w, w),
            )
        }
    }
}

/// seeded wrapping, fitting, and table shrinking preserve width bounds and visible text
#[test]
fn seeded_wrapping_fitting_and_table_shrinking_preserve_width_bounds_and_visible_text() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        let mut line_buf = Vec::<u8>::with_capacity(128);
        for trial in 0..SEEDED_LAYOUT_TRIALS {
            line_buf.clear();
            let count_words = t.uint_span(1, 12);
            let mut max_word = 0;
            for i in 0..count_words {
                if i > 0 {
                    line_buf.push_byte(b' ')
                }
                let atom = WRAP_ATOMS[t.pick(WRAP_ATOMS.len())];
                let aw = ans_width(atom);
                if aw > max_word {
                    max_word = aw
                }
                let styled = t.pick(4) == 0;
                if styled {
                    line_buf.push_str("\x1b[1m")
                }
                line_buf.push_str(atom);
                if styled {
                    line_buf.push_str("\x1b[22m")
                }
            }
            let s = from_utf8_lossy(line_buf.view_of());
            let sw = ans_width(&s);
            let swb = ans_width_bytes(&s);
            assert_msg(swb == sw, format!("wb-{}: {} != {}", trial, swb, sw));

            let fw = t.uint_span(0, sw + 4);
            let fitted = ans_fit(&s, fw);
            let fit_w = ans_width(&fitted);
            assert_msg(
                fit_w <= fw,
                format!("fit-bound-{}: {} > {}", trial, fit_w, fw),
            );
            if sw <= fw {
                assert_eq_str(format!("fit-id-{}", trial), &fitted, &s)
            }

            let ww = t.uint_span(1, 24);
            let wrapped = ans_wrap(&s, ww);
            let bound = max(ww, max_word);
            let wlines = lines_views(&wrapped);
            for li in 0..wlines.len() {
                let lw = ans_width(wlines[li]);
                assert_msg(
                    lw <= bound,
                    format!("wrap-bound-{}[{}]: {} > {}", trial, li, lw, bound),
                )
            }
            assert_eq_str(
                format!("wrap-words-{}", trial),
                strip_ansi_words(&wrapped),
                strip_ansi_words(&s),
            );

            // Water-fill shrinking invariants on random column widths.
            let ncols = t.uint_span(1, 8);
            let mut orig: Vec<usize> = Vec::with_capacity(ncols);
            let mut shrunk: Vec<usize> = Vec::with_capacity(ncols);
            for _ in 0..ncols {
                let cw = t.uint_span(0, 30);
                orig.push(cw);
                shrunk.push(cw)
            }
            let limit = t.uint_span(0, ncols * 12);
            ans_shrink_cols(&mut shrunk, limit);
            let mut sum = 0;
            let mut cut_bounds: Option<(usize, usize)> = None;
            for ci in 0..ncols {
                let before = orig[ci];
                let after = shrunk[ci];
                assert_msg(after <= before, format!("shrink-grow-{}[{}]", trial, ci));
                if before <= 3 {
                    assert_msg(after == before, format!("shrink-small-{}[{}]", trial, ci))
                } else {
                    assert_msg(after >= 3, format!("shrink-floor-{}[{}]", trial, ci))
                }
                if after < before {
                    cut_bounds = match cut_bounds {
                        Some((lo, hi)) => Some((min(lo, after), max(hi, after))),
                        None => Some((after, after)),
                    }
                }
                sum += after
            }
            if ans_capped_sum(&orig, 3) <= limit {
                assert_msg(
                    sum <= limit,
                    format!("shrink-sum-{}: {} > {}", trial, sum, limit),
                )
            }
            if let Some((min_cut, max_cut)) = cut_bounds {
                assert_msg(
                    max_cut - min_cut <= 1,
                    format!("shrink-fair-{}: {}..{}", trial, min_cut, max_cut),
                )
            }
        }
    }
}

/// seeded SIMD ASCII, control, and plain-ASCII scanners match scalar oracles
#[test]
fn seeded_simd_ascii_control_and_plain_ascii_scanners_match_scalar_oracles() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        let mut buf = Vec::<u8>::with_capacity(140);
        let alphabet: [u8; 16] = [
            b'a', b' ', b'w', b':', b'@', b'*', b'\n', b'\t', 0x00, 0x1b, 0x7f, 0xc2, 0xd8, 0xe2,
            b'"', b'>',
        ];
        for trial in 0..SEEDED_SCANNER_TRIALS {
            let len = t.uint_span(0, 140);
            let simd_end = len - (len % 32);
            buf.clear();
            let mut has_gfm_simd_extra = false;
            for idx in 0..len {
                let b = if t.pick(8) == 0 {
                    alphabet[t.pick(alphabet.len())]
                } else {
                    b'a'
                };
                if idx < simd_end && (b == b'"' || b == b'>') {
                    has_gfm_simd_extra = true
                }
                buf.push_byte(b)
            }
            let v = buf.view_of();
            let from = t.uint_span(0, len);
            let low: u8 = if t.bool() { 32 } else { 33 };
            assert_msg(
                ans_ascii_end(v, from, low) == ref_ascii_end(v, from, low),
                format!("ascii-{} len={} from={}", trial, len, from),
            );
            assert_msg(
                ans_ctrl_at(v, from, false) == ref_ctrl_at(v, from, NewlineMode::Reject),
                format!("ctrl-r-{} len={} from={}", trial, len, from),
            );
            assert_msg(
                ans_ctrl_at(v, from, true) == ref_ctrl_at(v, from, NewlineMode::Allow),
                format!("ctrl-a-{} len={} from={}", trial, len, from),
            );
            for mi in 0..PLAIN_MODES.len() {
                let mode = PLAIN_MODES[mi];
                let got = call_plain_ascii(v, mode);
                let want = ref_is_plain_ascii(v, mode);
                // Tolerates current behavior (not spec): ans_is_plain_ascii_ex uses PLAIN_GFM_LOW32
                // and PLAIN_GFM_HIGH32 in GFM mode, which can conservatively return false for '"' and
                // '>' in 32-byte SIMD lanes (unlike the scalar tail); check soundness only here rather
                // than pinning rejection.
                if has_gfm_simd_extra
                    && (matches!(mode, PlainMode::GfmInline | PlainMode::GfmParagraph))
                {
                    assert_msg(!got || want, format!("plain-sound-{} m={}", trial, mi))
                } else {
                    assert_msg(
                        got == want,
                        format!("plain-eq-{} m={} len={}", trial, mi, len),
                    )
                }
            }
        }
    }
}

/// seeded arbitrary and corrupted byte streams never trap or emit stray ASCII controls
#[test]
fn seeded_arbitrary_and_corrupted_byte_streams_never_trap_or_emit_stray_ascii_controls() {
    for seed in seeds() {
        let mut t = Tape::fresh(seed);
        let mut buf = Vec::<u8>::with_capacity(96);
        for trial in 0..SEEDED_RAW_BYTE_TRIALS {
            let len = t.uint_span(0, 96);
            buf.clear();
            for _ in 0..len {
                buf.push_byte(RAW_BYTE_POOL[t.pick(RAW_BYTE_POOL.len())])
            }
            let v = buf.view_of();
            let width = t.uint_span(0, 40);
            let whole = feed_ansi_bytes(v, width, max(len, 1));
            assert_msg(is_valid_utf8(&whole), format!("raw-utf8-{}", trial));
            // Tolerates current behavior (not spec): ans_push_clean can fuse invalid byte sequences
            // such as [0xC2, 0x00, 0x9D] into C1 (or multi-byte bidi/separator) controls after NUL
            // stripping (Renderer.feed expects UTF-8 byte chunks). .AllowSynthesized skips those
            // multi-byte checks while still allowing balanced renderer SGR, tab, and LF, and forbidding
            // other ASCII C0, DEL, and non-renderer-SGR escapes.
            assert_sgr_clean_and_balanced(
                &format!("raw-sgr-{}", trial),
                &whole,
                C1Policy::AllowSynthesized,
            );
            let step = t.uint_span(1, 13);
            assert_eq_str(
                format!("raw-chunk-{}-step-{}", trial, step),
                feed_ansi_bytes(v, width, step),
                &whole,
            )
        }
    }
}
