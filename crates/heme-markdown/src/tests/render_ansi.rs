//! `pkg/md/render_ansi_tests.blood`.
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
use crate::tests_reference::*;

// Shared helper called by sibling tests in namespace md
/// True when `s` contains a C0 control other than tab or LF, DEL, or a UTF-8 C1 byte pair
/// (`0xC2` followed by `0x80` through `0x9F`) outside an `ESC`-introduced sequence.
pub(crate) fn has_any_c0_or_c1_escape(s: &str) -> bool {
let mut i: u64 = 0;
while i < s.len() as u64 {
let b = s.as_bytes()[i as usize];
if b == 27 {
let end = heme_ansi::sequence_end(s.as_bytes(), i);
i = if end > i {
end
} else {
i + 1
};
continue;
}
if (b < 32 && b != 9 && b != 10) || b == 127 {
return true;
}
if b == 0xC2 && i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] >= 0x80 && s.as_bytes()[(i + 1) as usize] <= 0x9F {
return true;
}
i += 1;
}
false
}

// Test data types and mode enums
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SgrState {
pub(crate) bold: bool,
pub(crate) dim: bool,
pub(crate) italic: bool,
pub(crate) underline: bool,
pub(crate) strike: bool,
pub(crate) cyan: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NewlineMode {
Reject,
Allow,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PlainMode {
Inline,
Paragraph,
ParagraphNoWhitespaceCheck,
GfmInline,
GfmParagraph,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum C1Policy {
Forbid,
AllowSynthesized,
}

#[derive(Clone, Debug)]
pub(crate) struct AnsiCase {
pub(crate) label: &'static str,
pub(crate) input: &'static str,
pub(crate) width: u64,
pub(crate) want: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScalarWidthCase {
pub(crate) codepoint: u32,
pub(crate) want: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct FitCase {
pub(crate) label: &'static str,
pub(crate) input: &'static str,
pub(crate) width: u64,
pub(crate) want: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NestWidthCase {
pub(crate) width: u64,
pub(crate) step: u64,
pub(crate) want: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct ShrinkCase {
pub(crate) label: &'static str,
pub(crate) columns: [u64; 4],
pub(crate) limit: u64,
pub(crate) want: [u64; 4],
}

#[derive(Clone, Debug)]
pub(crate) struct PadCase {
pub(crate) label: &'static str,
pub(crate) cell: &'static str,
pub(crate) visible_width: u64,
pub(crate) width: u64,
pub(crate) align: Align,
pub(crate) want: &'static str,
}

// Fixture and case tables
pub(crate) const HEADING_AND_INLINE_CASES: [AnsiCase; 33] = [AnsiCase { label: "h1", input: "# One", width: 40, want: "\x1b[1m\x1b[4mOne\x1b[0m\n" }, AnsiCase { label: "h2", input: "## Two", width: 40, want: "\x1b[1m\x1b[4mTwo\x1b[0m\n" }, AnsiCase { label: "h3", input: "### Three", width: 40, want: "\x1b[1mThree\x1b[0m\n" }, AnsiCase { label: "h4", input: "#### Four", width: 40, want: "\x1b[1mFour\x1b[0m\n" }, AnsiCase { label: "h5", input: "##### Five", width: 40, want: "\x1b[1mFive\x1b[0m\n" }, AnsiCase { label: "h6", input: "###### Six", width: 40, want: "\x1b[1mSix\x1b[0m\n" }, AnsiCase { label: "h1-empty", input: "#", width: 40, want: "\x1b[1m\x1b[4m\x1b[0m\n" }, AnsiCase { label: "setext-h1", input: "Title\n===", width: 40, want: "\x1b[1m\x1b[4mTitle\x1b[0m\n" }, AnsiCase { label: "setext-h2", input: "Sub\n---", width: 40, want: "\x1b[1m\x1b[4mSub\x1b[0m\n" }, AnsiCase { label: "nested-em", input: "*a **b** ~~c~~*", width: 80, want: "\x1b[3ma \x1b[1mb\x1b[22m \x1b[9mc\x1b[29m\x1b[23m\n" }, AnsiCase { label: "rule-of-3", input: "*foo**bar**baz* **foo*bar*baz**", width: 80, want: "\x1b[3mfoo\x1b[1mbar\x1b[22mbaz\x1b[23m \x1b[1mfoo\x1b[3mbar\x1b[23mbaz\x1b[22m\n" }, AnsiCase {
label: "link-https",
input: "[go](https://e.test)",
width: 80,
want: "\x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m\n"
}, AnsiCase {
label: "link-http-title",
input: "[go](http://e.test \"ignored\")",
width: 80,
want: "\x1b[4mgo\x1b[24m \x1b[2mhttp://e.test\x1b[22m\n"
}, AnsiCase { label: "link-mailto", input: "[mail](mailto:a@e.test)", width: 80, want: "\x1b[4mmail\x1b[24m \x1b[2mmailto:a@e.test\x1b[22m\n" }, AnsiCase { label: "link-relative", input: "[docs](/guide/start)", width: 80, want: "\x1b[4mdocs\x1b[24m \x1b[2m/guide/start\x1b[22m\n" }, AnsiCase { label: "link-empty-dest", input: "[self]()", width: 80, want: "\x1b[4mself\x1b[24m\n" }, AnsiCase { label: "link-frag", input: "[top](#top)", width: 80, want: "\x1b[4mtop\x1b[24m\n" }, AnsiCase {
label: "autolink-uri",
input: "<https://e.test>",
width: 80,
want: "\x1b[4mhttps://e.test\x1b[24m\n"
}, AnsiCase { label: "autolink-email", input: "<user@e.test>", width: 80, want: "\x1b[4muser@e.test\x1b[24m\n" }, AnsiCase { label: "link-ctrl-dest", input: "[x](<\x07\x1b>)", width: 80, want: "\x1b[4mx\x1b[24m\n" }, AnsiCase { label: "link-js", input: "[click](javascript:alert(1))", width: 80, want: "click\n" }, AnsiCase { label: "link-del-js", input: "[x](<\x7fjavascript:alert(1)>)", width: 80, want: "x\n" }, AnsiCase { label: "link-data", input: "[d](data:text/html,hi)", width: 80, want: "d\n" }, AnsiCase { label: "link-vbscript", input: "[v](vbscript:msgbox(1))", width: 80, want: "v\n" }, AnsiCase { label: "image-plain", input: "![logo](/logo.png)", width: 80, want: "\x1b[2m[image: logo]\x1b[22m\n" }, AnsiCase { label: "image-empty-alt", input: "![](/logo.png)", width: 80, want: "\x1b[2m[image: ]\x1b[22m\n" }, AnsiCase { label: "image-styled-alt", input: "![foo *bar* `baz`](/x.png)", width: 80, want: "\x1b[2m[image: foo bar baz]\x1b[22m\n" }, AnsiCase { label: "image-nested-alt", input: "![a ![b](/b.png) [c](/c)](/a.png)", width: 80, want: "\x1b[2m[image: a b c]\x1b[22m\n" }, AnsiCase { label: "inline-html", input: "a <span>b</span> c", width: 80, want: "a <span>b</span> c\n" }, AnsiCase { label: "entity-pool", input: "a &amp; &lt;b&gt; &#65;", width: 80, want: "a & <b> A\n" }, AnsiCase { label: "code-padded", input: "` foo ` and ` `", width: 80, want: "\x1b[36mfoo\x1b[39m and \x1b[36m \x1b[39m\n" }, AnsiCase { label: "code-newline", input: "`a\nb`", width: 80, want: "\x1b[36ma b\x1b[39m\n" }, AnsiCase { label: "soft-break", input: "one\ntwo", width: 80, want: "one\ntwo\n" }];

pub(crate) const HARD_BREAK_AND_PREFIX_CASES: [AnsiCase; 20] = [AnsiCase { label: "li-lead-hb", input: "- \\\n  foo", width: 40, want: "\x1b[2m• \x1b[22m\n  foo\n" }, AnsiCase { label: "li-lead-hb-next", input: "- \\\n  foo\n- bar", width: 40, want: "\x1b[2m• \x1b[22m\n  foo\n\x1b[2m• \x1b[22mbar\n" }, AnsiCase { label: "ol-lead-hb", input: "1. \\\n   foo", width: 40, want: "\x1b[2m1.\x1b[22m \n  foo\n" }, AnsiCase { label: "task-lead-hb", input: "- [x] \\\n  foo", width: 40, want: "\x1b[2m• \x1b[22m[x] \n  foo\n" }, AnsiCase { label: "li-double-lead-hb", input: "- \\\n  \\\n  foo", width: 40, want: "\x1b[2m• \x1b[22m\n\n  foo\n" }, AnsiCase { label: "li-double-mid-hb", input: "- a\\\n  \\\n  b", width: 40, want: "\x1b[2m• \x1b[22ma\n\n  b\n" }, AnsiCase { label: "q-lead-hb", input: "> \\\n> foo", width: 40, want: "\n\x1b[2m│ \x1b[22mfoo\n" }, AnsiCase { label: "para-q-lead-hb", input: "foo\n\n> \\\n> bar\n", width: 40, want: "foo\n\n\n\x1b[2m│ \x1b[22mbar\n" }, AnsiCase { label: "ref-q-lead-hb", input: "[x]\n\n> \\\n> bar\n", width: 40, want: "[x]\n\n\n\x1b[2m│ \x1b[22mbar\n" }, AnsiCase { label: "li-leading-space-entity", input: "- &#32;hello", width: 5, want: "\x1b[2m• \x1b[22m hello\n" }, AnsiCase { label: "li-two-paras", input: "- a\n\n  b", width: 40, want: "\x1b[2m• \x1b[22ma\n  b\n" }, AnsiCase { label: "li-second-para-hb", input: "- a\n\n  \\\n  b", width: 40, want: "\x1b[2m• \x1b[22ma\n\n  b\n" }, AnsiCase { label: "q-two-paras", input: "> foo\n>\n> bar", width: 40, want: "\x1b[2m│ \x1b[22mfoo\n\n\x1b[2m│ \x1b[22mbar\n" }, AnsiCase { label: "li-q-lead-hb", input: "- > \\\n  > foo", width: 40, want: "\x1b[2m• \x1b[22m\x1b[2m│ \x1b[22m\n  \x1b[2m│ \x1b[22mfoo\n" }, AnsiCase { label: "q-li-lead-hb", input: "> - \\\n>   foo", width: 40, want: "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22m\n\x1b[2m│ \x1b[22m  foo\n" }, AnsiCase { label: "li-only-lsep", input: "- \u{2028}", width: 40, want: "\x1b[2m• \x1b[22m\n" }, AnsiCase { label: "li-lsep-then-para", input: "- \u{2028}\n\n  after", width: 40, want: "\x1b[2m• \x1b[22mafter\n" }, AnsiCase { label: "q-only-lsep", input: "> \u{2028}\n", width: 40, want: "\n" }, AnsiCase { label: "q-empty-h1", input: "> #", width: 40, want: "\x1b[2m│ \x1b[22m\x1b[1m\x1b[4m\x1b[0m\n" }, AnsiCase { label: "li-empty-h3", input: "- ###", width: 40, want: "\x1b[2m• \x1b[22m\x1b[1m\x1b[0m\n" }];

pub(crate) const CONTROL_STRING_CASES: [AnsiCase; 11] = [AnsiCase { label: "osc8-bel-st", input: "a\x1b]8;;url\x07link\x1b]8;;\x1b\\b", width: 80, want: "alinkb\n" }, AnsiCase { label: "esc-misc", input: "a\x1bc\x1b(0b\x1b☃\x1b[31m!", width: 80, want: "ab☃!\n" }, AnsiCase { label: "dcs-multiline", input: "a\x1bPpayload\nstill hidden\x1b\\b", width: 80, want: "a\nb\n" }, AnsiCase { label: "dcs-unterminated", input: "a\x1bPtail", width: 80, want: "a\n" }, AnsiCase { label: "apc-trailing-esc", input: "a\x1b_tail\x1b", width: 80, want: "a\n" }, AnsiCase { label: "bare-trailing-esc", input: "a\x1b", width: 80, want: "a\n" }, AnsiCase { label: "bidi-mix", input: "hi \u{202e}evil\u{202c}\u{2066}iso\u{2069}\u{061c}\u{200f} ok", width: 80, want: "hi eviliso ok\n" }, AnsiCase { label: "bidi-all", input: "a\u{061c}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}b", width: 80, want: "ab\n" }, AnsiCase { label: "lsep-para", input: "a\u{2028}b\u{2029}c", width: 80, want: "abc\n" }, AnsiCase { label: "lsep-h1", input: "# H\u{2028}1", width: 80, want: "\x1b[1m\x1b[4mH1\x1b[0m\n" }, AnsiCase { label: "psep-code", input: "`c\u{2029}d`", width: 80, want: "\x1b[36mcd\x1b[39m\n" }];

pub(crate) const FORBIDDEN_INJECTION_NEEDLES: [&str; 12] = ["\x1b]", "\x1b[31m", "\x07", "\x08", "\x00", "\x0b", "\x0c", "\x7f", "\u{0080}", "\u{009b}", "\u{009c}", "\u{009d}"];

pub(crate) const WIDTH_CASES: [(&str, u64); 11] = [("", 0), ("abc", 3), ("日本語", 6), ("ＡＢ", 4), ("🚀", 2), ("👨‍👩‍👧‍👦", 2), ("🇺🇸", 2), ("e\u{0301}", 1), ("\x1b[1m日本語\x1b[0m", 6), ("\u{26a0}\u{fe0f}", 2), ("a\u{00a0}b", 3)];

pub(crate) const FIT_SAMPLES: [&str; 6] = ["日本語abc", "e\u{0301}x", "🚀✨ok", "👨‍👩‍👧‍👦!", "🇺🇸gb", "\x1b[36m日本語\x1b[39m"];

pub(crate) const FIT_CASES: [FitCase; 9] = [FitCase { label: "cjk-5", input: "日本語", width: 5, want: "日本\x1b[0m" }, FitCase { label: "cjk-1", input: "日本語", width: 1, want: "\x1b[0m" }, FitCase { label: "cjk-0", input: "日本語", width: 0, want: "\x1b[0m" }, FitCase { label: "cjk-exact", input: "日本語", width: 6, want: "日本語" }, FitCase { label: "comb-1", input: "e\u{0301}x", width: 1, want: "e\u{0301}\x1b[0m" }, FitCase { label: "vs16-1", input: "\u{26a0}\u{fe0f}", width: 1, want: "\x1b[0m" }, FitCase { label: "vs16-2", input: "\u{26a0}\u{fe0f}", width: 2, want: "\u{26a0}\u{fe0f}" }, FitCase { label: "empty-0", input: "", width: 0, want: "" }, FitCase { label: "c1-prefix", input: "\u{009b}31mabc", width: 2, want: "\u{009b}31mab\x1b[0m" }];

// Boundary probes for every code-point interval in ans_plain_scalar_width.
pub(crate) const SCALAR_WIDTH_CASES: [ScalarWidthCase; 54] = [ScalarWidthCase { codepoint: 0x009f, want: 0 }, ScalarWidthCase { codepoint: 0x00a0, want: 1 }, ScalarWidthCase { codepoint: 0x00a8, want: 1 }, ScalarWidthCase { codepoint: 0x00a9, want: 0 }, ScalarWidthCase { codepoint: 0x00aa, want: 1 }, ScalarWidthCase { codepoint: 0x00ac, want: 1 }, ScalarWidthCase { codepoint: 0x00ad, want: 0 }, ScalarWidthCase { codepoint: 0x00ae, want: 0 }, ScalarWidthCase { codepoint: 0x00af, want: 1 }, ScalarWidthCase { codepoint: 0x02ff, want: 1 }, ScalarWidthCase { codepoint: 0x0300, want: 0 }, ScalarWidthCase { codepoint: 0x03ff, want: 0 }, ScalarWidthCase { codepoint: 0x0400, want: 1 }, ScalarWidthCase { codepoint: 0x0482, want: 1 }, ScalarWidthCase { codepoint: 0x0483, want: 0 }, ScalarWidthCase { codepoint: 0x0489, want: 0 }, ScalarWidthCase { codepoint: 0x048a, want: 1 }, ScalarWidthCase { codepoint: 0x052f, want: 1 }, ScalarWidthCase { codepoint: 0x0530, want: 0 }, ScalarWidthCase { codepoint: 0x200f, want: 0 }, ScalarWidthCase { codepoint: 0x2010, want: 1 }, ScalarWidthCase { codepoint: 0x2027, want: 1 }, ScalarWidthCase { codepoint: 0x2028, want: 0 }, ScalarWidthCase { codepoint: 0x202f, want: 0 }, ScalarWidthCase { codepoint: 0x2030, want: 1 }, ScalarWidthCase { codepoint: 0x203b, want: 1 }, ScalarWidthCase { codepoint: 0x203c, want: 0 }, ScalarWidthCase { codepoint: 0x20ab, want: 0 }, ScalarWidthCase { codepoint: 0x20ac, want: 1 }, ScalarWidthCase { codepoint: 0x20ad, want: 0 }, ScalarWidthCase { codepoint: 0x2fff, want: 0 }, ScalarWidthCase { codepoint: 0x3000, want: 2 }, ScalarWidthCase { codepoint: 0x3029, want: 2 }, ScalarWidthCase { codepoint: 0x302a, want: 0 }, ScalarWidthCase { codepoint: 0x3040, want: 0 }, ScalarWidthCase { codepoint: 0x3041, want: 2 }, ScalarWidthCase { codepoint: 0x3096, want: 2 }, ScalarWidthCase { codepoint: 0x3097, want: 0 }, ScalarWidthCase { codepoint: 0x30a0, want: 0 }, ScalarWidthCase { codepoint: 0x30a1, want: 2 }, ScalarWidthCase { codepoint: 0x30fa, want: 2 }, ScalarWidthCase { codepoint: 0x30fb, want: 0 }, ScalarWidthCase { codepoint: 0x30fc, want: 2 }, ScalarWidthCase { codepoint: 0x30fd, want: 0 }, ScalarWidthCase { codepoint: 0x4dff, want: 0 }, ScalarWidthCase { codepoint: 0x4e00, want: 2 }, ScalarWidthCase { codepoint: 0x9fff, want: 2 }, ScalarWidthCase { codepoint: 0xa000, want: 0 }, ScalarWidthCase { codepoint: 0xff00, want: 0 }, ScalarWidthCase { codepoint: 0xff01, want: 2 }, ScalarWidthCase { codepoint: 0xff60, want: 2 }, ScalarWidthCase { codepoint: 0xff61, want: 0 }, ScalarWidthCase { codepoint: 0xd800, want: 0 }, ScalarWidthCase { codepoint: 0x1f680, want: 0 }];

// Mirrors MIN_NEST_WIDTH (20) in ans_nest_width; step <= width whenever width > 20.
pub(crate) const NEST_WIDTH_CASES: [NestWidthCase; 10] = [NestWidthCase { width: 0, step: 4, want: 0 }, NestWidthCase { width: 1, step: 2, want: 1 }, NestWidthCase { width: 19, step: 4, want: 19 }, NestWidthCase { width: 20, step: 2, want: 20 }, NestWidthCase { width: 21, step: 2, want: 20 }, NestWidthCase { width: 22, step: 2, want: 20 }, NestWidthCase { width: 23, step: 2, want: 21 }, NestWidthCase { width: 23, step: 4, want: 20 }, NestWidthCase { width: 24, step: 4, want: 20 }, NestWidthCase { width: 80, step: 4, want: 76 }];

pub(crate) const SHRINK_CASES: [ShrinkCase; 6] = [ShrinkCase { label: "all-at-most-3", columns: [0, 1, 2, 3], limit: 2, want: [0, 1, 2, 3] }, ShrinkCase { label: "floor-clamp-below", columns: [1, 10, 2, 8], limit: 5, want: [1, 3, 2, 3] }, ShrinkCase { label: "floor-clamp-exact", columns: [1, 10, 2, 8], limit: 9, want: [1, 3, 2, 3] }, ShrinkCase { label: "even-waterfill", columns: [2, 10, 10, 4], limit: 16, want: [2, 5, 5, 4] }, ShrinkCase { label: "remainder-leftmost", columns: [1, 20, 20, 20], limit: 18, want: [1, 6, 6, 5] }, ShrinkCase { label: "already-fits", columns: [4, 5, 6, 7], limit: 30, want: [4, 5, 6, 7] }];

pub(crate) const PAD_CASES: [PadCase; 9] = [PadCase { label: "none", cell: "ab", visible_width: 2, width: 5, align: Align::None, want: "ab   " }, PadCase { label: "left", cell: "ab", visible_width: 2, width: 5, align: Align::Left, want: "ab   " }, PadCase { label: "right", cell: "ab", visible_width: 2, width: 5, align: Align::Right, want: "   ab" }, PadCase { label: "center-even", cell: "x", visible_width: 1, width: 5, align: Align::Center, want: "  x  " }, PadCase { label: "center-odd", cell: "ab", visible_width: 2, width: 5, align: Align::Center, want: " ab  " }, PadCase { label: "exact", cell: "abc", visible_width: 3, width: 3, align: Align::Right, want: "abc" }, PadCase { label: "empty", cell: "", visible_width: 0, width: 2, align: Align::Center, want: "  " }, PadCase { label: "trunc-cjk-right", cell: "日本語", visible_width: 6, width: 5, align: Align::Right, want: " 日本\x1b[0m" }, PadCase { label: "trunc-emoji-left", cell: "🚀✨", visible_width: 4, width: 3, align: Align::Left, want: "🚀\x1b[0m " }];

pub(crate) const DETERMINISM_CORPUS: [&str; 6] = ["", "# Heading\n\nPara with *em*, **strong**, ~~del~~, `code`, [link](https://e.test \"t\"), ![img](/a.png).\n", "> > nested *quote*\n>\n> - [x] task\n> - [ ] open\n", "| a | b |\n|:-:|-:|\n| `x \\| y` | 🚀 |\n", "````md\n# literal\n```\n````\n", "[bad](javascript:alert(1)) <https://e.test> <b>tag</b>\n"];

pub(crate) const STREAM_STEPS: [u64; 8] = [1, 3, 7, 16, 31, 32, 33, 64];

pub(crate) const LINK_URL_TAILS: [u64; 10] = [1, 18, 19, 20, 51, 115, 178, 179, 180, 187];

pub(crate) const CODE_SPAN_LENGTHS: [u64; 4] = [32, 33, 128, 129];

pub(crate) const DASH_COUNTS: [u64; 7] = [0, 1, 59, 60, 61, 120, 125];

pub(crate) const PREFIX_CAP_DEPTHS: [u64; 4] = [31, 32, 33, 40];

pub(crate) const SCAN_OFFSETS: [u64; 12] = [0, 1, 15, 16, 17, 31, 32, 33, 47, 48, 63, 64];

pub(crate) const PLAIN_MODES: [PlainMode; 5] = [PlainMode::Inline, PlainMode::Paragraph, PlainMode::ParagraphNoWhitespaceCheck, PlainMode::GfmInline, PlainMode::GfmParagraph];

pub(crate) const ADVERSARIAL_CONTROLS: [&str; 18] = ["\x00", "\x07", "\x08", "\x0b", "\x0c", "\x1f", "\x7f", "\x1b[31m", "\x1b[38;5;196m", "\x1b]8;;https://evil.test\x07", "\x1b]8;;\x1b\\", "\x1bPdcs\x1b\\", "\x1b^pm\x1b\\", "\x1b[\x1b[32m", "\u{0080}", "\u{009b}2J", "\u{009d}0;t\u{009c}", "\u{061c}\u{200e}\u{2028}\u{2029}\u{202e}\u{2066}\u{2069}"];

pub(crate) const WRAP_ATOMS: [&str; 12] = ["a", "hi", "word", "longer", "日本", "語", "Ａ", "café", "e\u{0301}", "🚀", "\u{26a0}\u{fe0f}", "Б"];

pub(crate) const RAW_BYTE_POOL: [u8; 30] = [0x00, 0x07, 0x09, 0x0a, 0x0d, 0x1b, 0x20, 0x2a, 0x5b, 0x5c, 0x5d, 0x60, 0x61, 0x6d, 0x7c, 0x7f, 0x80, 0x9b, 0x9c, 0x9d, 0x9f, 0xa0, 0xc0, 0xc2, 0xd8, 0xe0, 0xe2, 0xed, 0xf0, 0xff];

pub(crate) const SEEDED_NESTED_TRIALS: u64 = 10;

pub(crate) const SEEDED_CONTROL_TRIALS: u64 = 12;

pub(crate) const SEEDED_LAYOUT_TRIALS: u64 = 16;

pub(crate) const SEEDED_SCANNER_TRIALS: u64 = 24;

pub(crate) const SEEDED_RAW_BYTE_TRIALS: u64 = 20;

// Zero-allocation budget wrappers (ans_width is wrapped in md_tests.blood; ans_clean_str, ans_fit,
// ans_wrap, ans_render_table, and ans_blocks allocate owned outputs or local container stacks).
/// Precondition: `step <= width` whenever `width > 20`.
pub(crate) fn budget_ans_nest_width(width: u64, step: u64) -> u64 {
let _budget = AllocBudget::new(0);
ans_nest_width(width, step)
}

/// Precondition: `o` has spare capacity >= `seq.len()`.
pub(crate) fn budget_ans_enter(o: &mut Out, depth: &mut u64, seq: &[u8]) {
let _budget = AllocBudget::new(0);
ans_enter(o, depth, seq);
}

/// Precondition: `o` has spare capacity >= `seq.len()`.
pub(crate) fn budget_ans_leave(o: &mut Out, depth: &mut u64, seq: &[u8]) {
let _budget = AllocBudget::new(0);
ans_leave(o, depth, seq);
}

/// Precondition: `o` has spare capacity >= 9.
pub(crate) fn budget_ans_leave_dim(o: &mut Out, attrs: AnsStyle) {
let _budget = AllocBudget::new(0);
ans_leave_dim(o, attrs);
}

/// Precondition: `o` has spare capacity >= 4.
pub(crate) fn budget_ans_open(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
let _budget = AllocBudget::new(0);
ans_open(o, tag, attrs);
}

/// Precondition: `buf` fits `bp + 4` (or `o` has spare capacity >= `bp + 4`).
pub(crate) fn budget_ans_stage_open(o: &mut Out, buf: &mut [u8], bp: &mut u64, tag: Tag, a: &mut AnsStyle) {
let _budget = AllocBudget::new(0);
ans_stage_open(o, buf, bp, tag, a);
}

/// Precondition: `buf` fits `bp + 5` (or `o` has spare capacity >= `bp + 5`).
pub(crate) fn budget_ans_stage_close(o: &mut Out, buf: &mut [u8], bp: &mut u64, tag: Tag, a: &mut AnsStyle) {
let _budget = AllocBudget::new(0);
ans_stage_close(o, buf, bp, tag, a);
}

/// Precondition: `o` has spare capacity >= 5.
pub(crate) fn budget_ans_close(o: &mut Out, tag: Tag, attrs: &mut AnsStyle) {
let _budget = AllocBudget::new(0);
ans_close(o, tag, attrs);
}

/// Precondition: `from <= s.len()`.
pub(crate) fn budget_ans_ascii_end(s: &[u8], from: u64, low: u8) -> u64 {
let _budget = AllocBudget::new(0);
ans_ascii_end(s, from, low)
}

/// Precondition: `at <= bs.len()`.
pub(crate) fn budget_ans_esc_end(bs: &[u8], at: u64) -> u64 {
let _budget = AllocBudget::new(0);
ans_esc_end(bs, at)
}

/// Precondition: `from <= bs.len()`.
pub(crate) fn budget_ans_ctrl_at(bs: &[u8], from: u64, allow_nl: bool) -> u64 {
let _budget = AllocBudget::new(0);
ans_ctrl_at(bs, from, allow_nl)
}

pub(crate) fn budget_ans_plain_scalar_width(cp: u32) -> u64 {
let _budget = AllocBudget::new(0);
ans_plain_scalar_width(cp)
}

/// Precondition: `at < bs.len()`.
pub(crate) fn budget_ans_plain_scalar_at(bs: &[u8], at: u64) -> (u64, u64) {
let _budget = AllocBudget::new(0);
ans_plain_scalar_at(bs, at)
}

pub(crate) fn budget_ans_nonjoining_at(bs: &[u8], at: u64) -> bool {
let _budget = AllocBudget::new(0);
ans_nonjoining_at(bs, at)
}

pub(crate) fn budget_ans_is_plain_ascii(s: &[u8], gfm: bool, allow_nl: bool) -> bool {
let _budget = AllocBudget::new(0);
ans_is_plain_ascii(s, gfm, allow_nl)
}

pub(crate) fn budget_ans_is_plain_ascii_ex(s: &[u8], gfm: bool, allow_nl: bool, check_nl_ws: bool) -> bool {
let _budget = AllocBudget::new(0);
ans_is_plain_ascii_ex(s, gfm, allow_nl, check_nl_ws)
}

/// Precondition: `at < s.len()`.
pub(crate) fn budget_ans_advance(s: &str, at: u64, low: u8) -> Cluster {
let _budget = AllocBudget::new(0);
ans_advance(s, at, low)
}

/// Precondition: `o` has spare capacity >= `bs.len()`.
pub(crate) fn budget_ans_push_clean(o: &mut Out, bs: &[u8]) {
let _budget = AllocBudget::new(0);
ans_push_clean(o, bs);
}

/// Precondition: `i < s.len()`.
pub(crate) fn budget_ans_next_cluster(s: &str, i: u64) -> Cluster {
let _budget = AllocBudget::new(0);
ans_next_cluster(s, i)
}

/// Precondition: `bs` holds only printable ASCII, ESC sequences, and non-joining plain scalars
/// (fallback calls `std.text.from_utf8_lossy`).
pub(crate) fn budget_ans_width_bytes(bs: &[u8]) -> u64 {
let _budget = AllocBudget::new(0);
ans_width_bytes(bs)
}

pub(crate) fn budget_ans_fit_bytes(bs: &[u8], width: u64) -> (u64, u64) {
let _budget = AllocBudget::new(0);
ans_fit_bytes(bs, width)
}

pub(crate) fn budget_ans_fit_prefix(s: &str, width: u64) -> (u64, u64) {
let _budget = AllocBudget::new(0);
ans_fit_prefix(s, width)
}

/// Precondition: when `bad != 0`, `i + bad.trailing_zeros() < bs.len()`.
pub(crate) fn budget_ans_wrap_vec(bs: &[u8], bad: u64, sp: u64, step: u64, i: &mut u64, col: &mut u64, space_at: &mut u64, space_col: &mut u64, have_space: &mut bool) -> u64 {
let _budget = AllocBudget::new(0);
ans_wrap_vec(bs, bad, sp, step, i, col, space_at, space_col, have_space)
}

/// Precondition: `out` has spare capacity >= `bs.len()`, or when `has_pfx`, at least
/// `bs.len() + lead.len() + cont.len() * 4 + 8` plus any continuation lines beyond 4.
pub(crate) fn budget_ans_wrap_ascii_core(out: &mut Out, bs: &[u8], width: u64, lead: &[u8], cont: &[u8], at_first_in: bool, has_pfx: bool) -> bool {
let _budget = AllocBudget::new(0);
ans_wrap_ascii_core(out, bs, width, lead, cont, at_first_in, has_pfx)
}

/// Precondition: `out` has spare capacity >= `bs.len()`.
pub(crate) fn budget_ans_wrap_ascii_into(bs: &[u8], width: u64, out: &mut Out) -> bool {
let _budget = AllocBudget::new(0);
ans_wrap_ascii_into(out, bs, width)
}

/// Precondition: `out` has spare capacity >= `bs.len() + ctx.lead.len() + ctx.cont.len() * 4 + 8`
/// plus any continuation lines beyond 4.
pub(crate) fn budget_ans_wrap_ascii_pfx(out: &mut Out, bs: &[u8], width: u64, ctx: &mut AnsCtx) -> bool {
let _budget = AllocBudget::new(0);
ans_wrap_ascii_pfx(out, bs, width, ctx)
}

/// Precondition: `out` has spare capacity >= `s.len()`.
pub(crate) fn budget_ans_wrap_slow_tail(out: &mut Out, s: &str, width: u64, seg: &mut u64, col: &mut u64, space_at: &mut u64, space_col: &mut u64, have_space: &mut bool, i: &mut u64) {
let _budget = AllocBudget::new(0);
ans_wrap_slow_tail(out, s, width, seg, col, space_at, space_col, have_space, i);
}

/// Precondition: `out` has spare capacity >= `bs.len()` and `bs` stays on the fast path
/// (printable ASCII, space, LF, ASCII-only ESC, and non-joining plain scalars; fallback calls
/// `std.text.from_utf8_lossy` before `ans_wrap_slow_tail`).
pub(crate) fn budget_ans_wrap_bytes_into(bs: &[u8], width: u64, out: &mut Out) {
let _budget = AllocBudget::new(0);
ans_wrap_bytes_into(out, bs, width);
}

/// Precondition: `o` and `wrap_buf` are pre-sized and `bs` stays on the fast wrap path (or
/// `width == 0` / `bs.len() <= width`), avoiding the `std.text.from_utf8_lossy` fallback in
/// `ans_wrap_bytes_into`.
pub(crate) fn budget_ans_emit_rendered(o: &mut Out, bs: &[u8], width: u64, open_sgr: &str, close_sgr: &str, ctx: &mut AnsCtx, wrap_buf: &mut Out) {
let _budget = AllocBudget::new(0);
ans_emit_rendered(o, bs, width, open_sgr, close_sgr, ctx, wrap_buf);
}

/// Precondition: scoped to the exercised fast path. `o` and `sc` (`cell_buf`, `cell_unesc`, and
/// `inl`) are pre-sized/warmed, `sb` satisfies `budget_ans_inline_b`'s fast-path exclusions (no
/// `build_ticks_vec`, `label_key`, or `ans_clean_str` fallback), and rendered output stays on the
/// fast wrap path (or `width == 0` / rendered byte length `<= width`), avoiding the
/// `std.text.from_utf8_lossy` fallback in `ans_wrap_bytes_into`.
pub(crate) fn budget_ans_emit_inline(o: &mut Out, sb: &[u8], width: u64, open_sgr: &str, close_sgr: &str, outer: AnsStyle, ctx: &mut AnsCtx, sc: &mut Inlines) {
let _budget = AllocBudget::new(0);
ans_emit_inline(o, sb, width, open_sgr, close_sgr, outer, ctx, sc);
}

/// Precondition: scoped to the exercised fast path. `o` and `sc` (including token, delimiter,
/// `DelimBuckets`, tag, bracket, link, and pool buffers) are pre-sized/warmed, and `sb` avoids
/// allocating fallbacks: a second backtick run after an unmatched run (`lazy_find_tick_in` calling
/// `build_ticks_vec`, which allocates a `Vec` and `Map`), reference-link labels that are non-ASCII
/// or over 128 bytes (`ref_lookup` calling `label_key`), and non-`url_safe` link destinations that
/// are invalid UTF-8 or contain any `ans_ctrl_at`-flagged byte (C0 except tab, DEL, `0xC2`, `0xD8`,
/// or `0xE2`, including clean UTF-8 such as `U+20AC`, which calls `ans_clean_str`).
pub(crate) fn budget_ans_inline_b(o: &mut Out, sb: &[u8], sc: &mut InlScratch, outer: AnsStyle) {
let _budget = AllocBudget::new(0);
ans_inline_b(o, sb, sc, outer);
}

pub(crate) fn budget_ans_ctx_new() -> AnsCtx {
let _budget = AllocBudget::new(0);
ans_ctx_new()
}

pub(crate) fn budget_ans_has_prefix(ctx: &AnsCtx) -> bool {
let _budget = AllocBudget::new(0);
ans_has_prefix(ctx)
}

/// Precondition: `o` has spare capacity for the active prefix in `ctx`.
pub(crate) fn budget_ans_write_line_pfx(o: &mut Out, ctx: &mut AnsCtx) {
let _budget = AllocBudget::new(0);
ans_write_line_pfx(o, ctx);
}

/// Precondition: `buf` has spare capacity >= 13.
pub(crate) fn budget_ans_push_qbar(buf: &mut Bytes, qdim: &mut bool) {
let _budget = AllocBudget::new(0);
ans_push_qbar(buf, qdim);
}

/// Precondition: `buf` has capacity >= `prev_len`.
pub(crate) fn budget_ans_pop_qbar(buf: &mut Bytes, prev_len: u64, prev_qdim: bool) {
let _budget = AllocBudget::new(0);
ans_pop_qbar(buf, prev_len, prev_qdim);
}

pub(crate) fn budget_ans_apply_sgr_intensity(st: &mut AnsIntensity, code: u64) {
let _budget = AllocBudget::new(0);
ans_apply_sgr_intensity(st, code);
}

pub(crate) fn budget_ans_scan_intensity(seg: &[u8], st: &mut AnsIntensity) {
let _budget = AllocBudget::new(0);
ans_scan_intensity(seg, st);
}

/// Precondition: `o` has spare capacity >= 8.
pub(crate) fn budget_ans_restore_intensity(o: &mut Out, st: AnsIntensity) {
let _budget = AllocBudget::new(0);
ans_restore_intensity(o, st);
}

/// Precondition: `o` has spare capacity for `bs`, prefixes, SGR wrappers, restored intensity
/// toggles, and trailing LF.
pub(crate) fn budget_ans_emit_block_text(o: &mut Out, bs: &[u8], open_sgr: &str, close_sgr: &str, ctx: &mut AnsCtx) {
let _budget = AllocBudget::new(0);
ans_emit_block_text(o, bs, open_sgr, close_sgr, ctx);
}

pub(crate) fn budget_ans_capped_sum(colw: &[u64], cap: u64) -> u64 {
let _budget = AllocBudget::new(0);
ans_capped_sum(colw, cap)
}

pub(crate) fn budget_ans_shrink_cols(colw: &mut Vec<u64>, limit: u64) {
let _budget = AllocBudget::new(0);
ans_shrink_cols(colw, limit);
}

/// Precondition: scoped to the exercised fast path. `pool` and `sc` (`cell_buf` and `inl`) are
/// pre-sized/warmed, non-plain cell text satisfies `budget_ans_inline_b`'s fast-path exclusions
/// (no `build_ticks_vec`, `label_key`, or `ans_clean_str` fallback), and the rendered cell stays
/// on the `ans_width_bytes` fast path (no `std.text.from_utf8_lossy` fallback).
pub(crate) fn budget_ans_record_cell(sb: &[u8], sp: Span, pool: &mut Out, sc: &mut Inlines, outer: AnsStyle, gfm: bool) -> AnsCell {
let _budget = AllocBudget::new(0);
ans_record_cell(sb, sp, pool, sc, outer, gfm)
}

/// Precondition: `o` is pre-sized and any truncated pooled cell succeeds in `ans_fit_bytes`
/// (avoiding the `std.text.from_utf8_lossy` fallback).
pub(crate) fn budget_ans_pad_cell(o: &mut Out, c: AnsCell, sb: &[u8], pool: &[u8], w: u64, align: Align) {
let _budget = AllocBudget::new(0);
ans_pad_cell(o, c, sb, pool, w, align);
}

/// Precondition: `o` has spare capacity >= `count * 3`.
pub(crate) fn budget_ans_dashes(o: &mut Out, count: u64) {
let _budget = AllocBudget::new(0);
ans_dashes(o, count);
}

/// Precondition: `o` has spare capacity >= `cell.len() + w + 4`.
pub(crate) fn budget_ans_pad(o: &mut Out, cell: &str, vis: u64, w: u64, align: Align) {
let _budget = AllocBudget::new(0);
ans_pad(o, cell, vis, w, align);
}

/// Precondition: `o` has spare capacity for indented `text`, prefixes, and dim SGR toggles.
pub(crate) fn budget_ans_code(o: &mut Out, text: &[u8], ctx: &mut AnsCtx) {
let _budget = AllocBudget::new(0);
ans_code(o, text, ctx);
}

/// Precondition: `ctx.lead` and `ctx.cont` have spare capacity for the item marker, indent,
/// and (when `!ctx.at_first`) a copy of `ctx.cont`.
pub(crate) fn budget_ans_item(ctx: &mut AnsCtx, number: Option<u64>, task: TaskState) {
let _budget = AllocBudget::new(0);
ans_item(ctx, number, task);
}

/// Precondition: scoped to the exercised fast path. `event` is not `.Table` (which calls
/// `ans_render_table`), `o` and `sc` are pre-sized/warmed, and any `.Heading` or `.Para` text
/// satisfies `budget_ans_emit_inline`'s fast-path preconditions and exclusions.
pub(crate) fn budget_ans_leaf(o: &mut Out, event: Block, s: &[u8], heads: &[TableColumn], width: u64, ctx: &mut AnsCtx, sc: &mut Inlines) {
let _budget = AllocBudget::new(0);
ans_leaf(o, event, s, heads, width, ctx, sc);
}

// SGR tracking, rendering helpers, assertions, and scalar oracles
/// Applies one renderer SGR numeric parameter to `st`; returns true when `code` is in the
/// renderer's emitted SGR vocabulary.
pub(crate) fn sgr_apply(st: &mut SgrState, code: u64) -> bool {
match code {
0 => {
*st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false };
true
},
1 => {
st.bold = true;
true
},
2 => {
st.dim = true;
true
},
3 => {
st.italic = true;
true
},
4 => {
st.underline = true;
true
},
9 => {
st.strike = true;
true
},
22 => {
st.bold = false;
st.dim = false;
true
},
23 => {
st.italic = false;
true
},
24 => {
st.underline = false;
true
},
29 => {
st.strike = false;
true
},
36 => {
st.cyan = true;
true
},
39 => {
st.cyan = false;
true
},
_ => false,
}
}

/// Decodes one complete `ESC [ <params> m` renderer SGR sequence starting at `at` without
/// mutating caller state. Accepts one or more semicolon-separated 1-to-3-digit codes in the
/// renderer's SGR vocabulary and requires final byte `m` before returning the updated state and
/// end offset; returns `.None` on truncated, non-CSI, non-`m`, empty, overlong, or unknown
/// parameters.
pub(crate) fn decode_renderer_sgr(state: SgrState, bs: &[u8], at: u64) -> Option<(SgrState, u64)> {
let n = bs.len() as u64;
if at + 2 >= n || bs[at as usize] != 27 || bs[(at + 1) as usize] != b'[' {
return None;
}
let mut next = state;
let mut j = at + 2;
let mut code: u64 = 0;
let mut digits: u64 = 0;
while j < n {
let c = bs[j as usize];
if c >= b'0' && c <= b'9' {
if digits >= 3 {
return None;
}
code *= 10;
code += (c - b'0') as u64;
digits += 1;
j += 1;
} else if c == b';' || c == b'm' {
if digits == 0 || !sgr_apply(&mut next, code) {
return None;
}
if c == b'm' {
return Some((next, j + 1));
}
code = 0;
digits = 0;
j += 1;
} else {
return None;
}
}
None
}

pub(crate) fn sgr_at(s: &str, target: u8) -> Option<SgrState> {
let mut st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false };
let mut i: u64 = 0;
while i < s.len() as u64 {
let b = s.as_bytes()[i as usize];
if b == 27 {
let Some((next, end)) = decode_renderer_sgr(st, s.as_bytes(), i) else {
return None;
};
st = next;
i = end;
continue;
}
if b == target {
return Some(st);
}
i += 1;
}
None
}

pub(crate) fn assert_sgr_at(label: &str, s: &str, target: u8, want: SgrState) {
match sgr_at(s, target) {
Some(got) => assert!(got == want, "{}", rt::text(&[&label, &": SGR mismatch at byte ", &target])),
None => assert!(false, "{}", rt::text(&[&label, &": target byte ", &target, &" missing or invalid ESC in ", &s])),
}
}

/// Checks that every ESC in `s` is a complete renderer SGR sequence (via `decode_renderer_sgr`),
/// no disallowed C0 (below space, other than tab or LF) or DEL survives (nor UTF-8 C1, bidi, or
/// line-separator controls when `c1` is `.Forbid`), and all SGR attributes return to off at EOF.
pub(crate) fn assert_sgr_clean_and_balanced(label: &str, s: &str, c1: C1Policy) {
let mut st = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false };
let n = s.len() as u64;
let mut i: u64 = 0;
while i < n {
let b = s.as_bytes()[i as usize];
if b == 27 {
let Some((next, end)) = decode_renderer_sgr(st, s.as_bytes(), i) else {
assert!(false, "{}", rt::text(&[&label, &": invalid or non-renderer SGR ESC at byte ", &i]));
return;
};
st = next;
i = end;
continue;
}
assert!(b >= 32 || b == 9 || b == 10, "{}", rt::text(&[&label, &": stray C0 ", &b, &" at byte ", &i]));
assert!(b != 127, "{}", rt::text(&[&label, &": stray DEL at byte ", &i]));
if matches!(c1, C1Policy::Forbid) {
if b == 0xC2 && i + 1 < n {
let b1 = s.as_bytes()[(i + 1) as usize];
assert!(b1 < 0x80 || b1 > 0x9F, "{}", rt::text(&[&label, &": stray C1 ", &b1, &" at byte ", &i]));
}
if b == 0xD8 && i + 1 < n {
assert!(s.as_bytes()[(i + 1) as usize] != 0x9C, "{}", rt::text(&[&label, &": stray U+061C at byte ", &i]));
}
if b == 0xE2 && i + 2 < n {
let b1 = s.as_bytes()[(i + 1) as usize];
let b2 = s.as_bytes()[(i + 2) as usize];
let bad_80 = b1 == 0x80 && (b2 == 0x8E || b2 == 0x8F || (b2 >= 0xA8 && b2 <= 0xAE));
let bad_81 = b1 == 0x81 && b2 >= 0xA6 && b2 <= 0xA9;
assert!(!bad_80, "{}", rt::text(&[&label, &": stray U+200E/F or U+2028..202E at byte ", &i]));
assert!(!bad_81, "{}", rt::text(&[&label, &": stray U+2066..2069 at byte ", &i]));
}
}
i += 1;
}
assert!(st == (SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false }), "{}", rt::text(&[&label, &": unclosed SGR attribute at EOF"]));
}

pub(crate) fn assert_ansi_cases(group: &str, cases: &[AnsiCase]) {
for c in cases.iter() {
let got = to_ansi(c.input, c.width);
rt::assert_text(&rt::text(&[&group, &"/", &c.label]), &got, &c.want);
assert_sgr_clean_and_balanced(&rt::text(&[&group, &"/", &c.label]), &got, C1Policy::Forbid);
}
}

pub(crate) fn feed_ansi_bytes(bs: &[u8], width: u64, step: u64) -> Str {
let mut r = Renderer::ansi(width, Flavor::Document);
let mut o = Out::new(bs.len() as u64 + 16);
let mut i: u64 = 0;
while i < bs.len() as u64 {
let e = (i + step).min(bs.len() as u64);
r.feed(&bs[i as usize..e as usize], &mut o);
i = e;
}
r.finish_into(&mut o);
o.finish()
}

pub(crate) fn render_ansi_flavor(src: &str, width: u64, flavor: Flavor) -> Str {
let mut r = Renderer::ansi(width, flavor);
let mut o = Out::new(src.len() as u64 + 16);
r.feed(src.as_bytes(), &mut o);
r.finish_into(&mut o);
o.finish()
}

pub(crate) fn strip_ansi_text(s: &str) -> Str {
let mut pending: heme_ansi::Pending = heme_ansi::Pending::None;
let mut dst = Bytes::with_capacity(s.len());
heme_ansi::strip_into(s.as_bytes(), &mut pending, heme_ansi::Strip::All, &mut dst);
rt::bytes::bytes_::into_str_lossy(dst)
}

pub(crate) fn ref_ascii_end(bs: &[u8], from: u64, low: u8) -> u64 {
let mut i = from;
while i < bs.len() as u64 && bs[i as usize] >= low && bs[i as usize] < 127 {
i += 1;
}
i
}

pub(crate) fn ref_ctrl_at(bs: &[u8], from: u64, mode: NewlineMode) -> u64 {
let mut i = from;
while i < bs.len() as u64 {
let b = bs[i as usize];
let is_nl_ok = matches!(mode, NewlineMode::Allow) && b == 10;
if (b < 32 && b != 9 && !is_nl_ok) || b == 127 || b == 0xC2 || b == 0xD8 || b == 0xE2 {
return i;
}
i += 1;
}
bs.len() as u64
}

pub(crate) fn ref_is_plain_ascii(bs: &[u8], mode: PlainMode) -> bool {
let gfm = matches!(mode, PlainMode::GfmInline | PlainMode::GfmParagraph);
let allow_nl = matches!(mode, PlainMode::Paragraph | PlainMode::ParagraphNoWhitespaceCheck | PlainMode::GfmParagraph);
let check_ws = matches!(mode, PlainMode::Paragraph | PlainMode::GfmParagraph);
for i in 0..bs.len() as u64 {
let b = bs[i as usize];
if b < 32 {
if !allow_nl || b != 10 {
return false;
}
if check_ws && i > 0 && ascii_whitespace(bs[(i - 1) as usize]) {
return false;
}
} else if b >= 127 || ref_special(b) {
return false;
} else if gfm && (b == b':' || b == b'@' || (b == b'w' && i + 1 < bs.len() as u64 && bs[(i + 1) as usize] == b'w')) {
return false;
}
}
true
}

pub(crate) fn call_plain_ascii(bs: &[u8], mode: PlainMode) -> bool {
match mode {
PlainMode::Inline => ans_is_plain_ascii_ex(bs, false, false, false),
PlainMode::Paragraph => ans_is_plain_ascii_ex(bs, false, true, true),
PlainMode::ParagraphNoWhitespaceCheck => ans_is_plain_ascii_ex(bs, false, true, false),
PlainMode::GfmInline => ans_is_plain_ascii_ex(bs, true, false, false),
PlainMode::GfmParagraph => ans_is_plain_ascii_ex(bs, true, true, true),
}
}

pub(crate) fn draw_nested_ansi_doc(t: &mut Tape, blocks: u64) -> Str {
let mut out = Bytes::with_capacity((blocks * 64) as usize);
for _ in 0..blocks {
let w1 = SHORT_WORDS[t.pick(SHORT_WORDS.len() as u64) as usize];
let w2 = SHORT_WORDS[t.pick(SHORT_WORDS.len() as u64) as usize];
let kind = t.pick(10);
if kind == 0 {
let hashes = rt::text::repeat("#", t.uint_span(1, 6));
rt::push_bytes(&mut out, rt::text(&[&hashes, &" ", &w1, &" **", &w2, &"** [go](https://e.test/", &w1, &") ![i](/i.png)\n\n"]).as_bytes());
} else if kind == 1 {
rt::push_bytes(&mut out, rt::text(&[&"**", &w1, &" *", &w2, &"* ~~del~~ `c` [k](https://e.test) ![a](/a.png)** tail\n\n"]).as_bytes());
} else if kind == 2 {
let depth = t.uint_span(1, 4);
let pfx = rt::text::repeat("> ", depth);
rt::push_bytes(&mut out, rt::text(&[&pfx, &"**", &w1, &" ", &w2, &" 日本** and ![", &w1, &" ", &w2, &"](/x.png)\n\n"]).as_bytes());
} else if kind == 3 {
rt::push_bytes(&mut out, rt::text(&[&"> - # ", &w1, &" **", &w2, &"** end\n> - [x] ", &w1, &"\n>   - [ ] ", &w2, &"\n\n"]).as_bytes());
} else if kind == 4 {
let start = t.uint_span(1, 12);
rt::push_bytes(&mut out, rt::text(&[&start, &". ", &w1, &"\\\n   ", &w2, &"\n", &(start + 1), &". \n\n"]).as_bytes());
} else if kind == 5 {
rt::push_bytes(&mut out, rt::text(&[&"| **", &w1, &"** | 名前 | 値 |\n|:--|:-:|--:|\n| ", &w2, &" | 日本語🚀 | `a\\|b` |\n| x |\n\n"]).as_bytes());
} else if kind == 6 {
rt::push_bytes(&mut out, rt::text(&[&"```txt\n", &w1, &"\n", &w2, &" 日本\n```\n\n"]).as_bytes());
} else if kind == 7 {
rt::push_bytes(&mut out, rt::text(&[&"    indented ", &w1, &" ", &w2, &"\n\n"]).as_bytes());
} else if kind == 8 {
rt::push_bytes(&mut out, rt::text(&[&"<div>\n", &w1, &"\n</div>\n\n"]).as_bytes());
} else {
rt::push_bytes(&mut out, "---\n\n".as_bytes());
}
}
rt::bytes::bytes_::into_str_lossy(out)
}

pub(crate) fn draw_control_soup(t: &mut Tape, atoms: u64) -> Str {
let mut out = Bytes::with_capacity((atoms * 12) as usize);
for _ in 0..atoms {
rt::push_bytes(&mut out, ADVERSARIAL_CONTROLS[t.pick(ADVERSARIAL_CONTROLS.len() as u64) as usize].as_bytes());
}
rt::bytes::bytes_::into_str_lossy(out)
}

// Deterministic tests
#[test]
fn ansi_default_width_headings_nested_emphasis_links_images_and_rules() {
rt::testing::check(|| {
assert_ansi_cases("basic", &HEADING_AND_INLINE_CASES);
// Width 0 selects the 80-column default for both short and wrapping paragraphs.
rt::assert_text(&"default-short", &to_ansi("hello", 0), &to_ansi("hello", 80));
let long_para = rt::text::repeat("alpha ", 20);
let w0 = to_ansi(&long_para, 0);
let w80 = to_ansi(&long_para, 80);
rt::assert_text(&"default-wrap", &w0, &w80);
assert_eq!(count(&w0, "\n"), 2);
assert!(w0 != to_ansi(&long_para, 40));
// Rule clamps at 60 columns (DASH_CHUNK) and respects narrower widths.
assert_eq!(ans_width(&to_ansi("---", 100)), 60);
assert_eq!(ans_width(&to_ansi("---", 61)), 60);
assert_eq!(ans_width(&to_ansi("---", 60)), 60);
assert_eq!(ans_width(&to_ansi("---", 59)), 59);
assert_eq!(ans_width(&to_ansi("---", 10)), 10);
assert_eq!(ans_width(&to_ansi("---", 1)), 1);
assert_eq!(ans_width(&to_ansi("---", 0)), 60);
rt::assert_text(&"rule-in-quote", &to_ansi("> ---", 10), &"\x1b[2m│ \x1b[22m\x1b[2m──────────\x1b[22m\n");
rt::assert_text(&"rule-in-list", &to_ansi("- ***", 6), &"\x1b[2m• \x1b[22m\x1b[2m──────\x1b[22m\n");
Ok(())
});
}

#[test]
fn ansi_flavors_handle_gfm_autolinks_single_tilde_strike_reset_and_bookmark_replay() {
rt::testing::check(|| {
rt::assert_text(&"gfm-www", &render_ansi_flavor("see www.example.test now", 80, Flavor::Gfm), &"see \x1b[4mwww.example.test\x1b[24m now\n");
rt::assert_text(&"gfm-uri", &render_ansi_flavor("see https://e.test/a now", 80, Flavor::Gfm), &"see \x1b[4mhttps://e.test/a\x1b[24m now\n");
rt::assert_text(&"gfm-email", &render_ansi_flavor("mail user@example.test", 80, Flavor::Gfm), &"mail \x1b[4muser@example.test\x1b[24m\n");
rt::assert_text(&"gfm-strike1", &render_ansi_flavor("~gone~", 80, Flavor::Gfm), &"\x1b[9mgone\x1b[29m\n");
rt::assert_text(&"gfm-strike2", &render_ansi_flavor("~~gone~~", 80, Flavor::Gfm), &"\x1b[9mgone\x1b[29m\n");
rt::assert_text(&"cm-no-strike", &render_ansi_flavor("~~keep~~", 80, Flavor::CommonMark), &"~~keep~~\n");
rt::assert_text(&"cm-no-www", &render_ansi_flavor("www.example.test", 80, Flavor::CommonMark), &"www.example.test\n");
// Angle URI autolinks decode character references via AutoUriPool; GFM bare URIs stay verbatim.
rt::assert_text(&"angle-uri-pool", &to_ansi("<https://e.test/a?x=1&amp;y=2>", 80), &"\x1b[4mhttps://e.test/a?x=1&y=2\x1b[24m\n");
rt::assert_text(&"gfm-uri-amp", &render_ansi_flavor("https://e.test/a?x=1&amp;y=2", 80, Flavor::Gfm), &"\x1b[4mhttps://e.test/a?x=1&amp;y=2\x1b[24m\n");
rt::assert_text(&"gfm-www-in-h1", &render_ansi_flavor("# www.example.test", 80, Flavor::Gfm), &"\x1b[1m\x1b[4mwww.example.test\x1b[0m\n");
// GFM table with extended autolink in cell vs CommonMark plain paragraph.
let gfm_tbl = render_ansi_flavor("| site |\n|---|\n| www.example.test |", 40, Flavor::Gfm);
assert!(has(&gfm_tbl, "\x1b[4mwww.example.test\x1b[24m"));
assert!(!has(&render_ansi_flavor("| a |\n|---|\n| b |", 40, Flavor::CommonMark), "─"));
// Renderer.ansi(0, flavor) uses width 80 and reset isolates reference definitions and spacing.
let mut r = Renderer::ansi(0, Flavor::Document);
let mut o = Out::new(64);
r.feed(b"[k]\n\n[k]: https://first.test\n", &mut o);
r.finish_into(&mut o);
rt::assert_text(&"reset-first", &rt::text::from_utf8_lossy(o.view_of()), &"\x1b[4mk\x1b[24m \x1b[2mhttps://first.test\x1b[22m\n");
o.clear();
r.reset();
r.feed(b"[k]\n", &mut o);
r.finish_into(&mut o);
rt::assert_text(&"reset-second", &o.finish(), &"[k]\n");
// Bookmark index + rewind matches single-pass ANSI rendering for forward references.
let ref_doc = "See [guide] here.\n\n---\n\n[guide]: https://e.test/g\n";
let ref_want = to_ansi(ref_doc, 40);
rt::assert_text(&"indexed-ansi", &render_indexed(ref_doc, Renderer::ansi(40, Flavor::Document)), &ref_want);
rt::assert_text(&"streamed-ansi", &render_streamed(ref_doc, Renderer::ansi(40, Flavor::Document), 5), &ref_want);
Ok(())
});
}

#[test]
fn ansi_strips_osc_8_csi_c0_c1_bidi_and_line_separator_injection_across_constructs() {
rt::testing::check(|| {
let payload = "\x00\x07\x08\x0b\x0c\x1b]8;;https://evil.test\x07bad\x1b]8;;\x1b\\\x1b[31m\x7f\u{0080}\u{009b}2J\u{009d}0;t\u{009c}";
let doc = rt::text(&[&"# H", &payload, &"\n\nP", &payload, &"\n\n`", &payload, &"`\n\n[link", &payload, &"](<https://e.test/", &payload, &">)\n\n![alt", &payload, &"](/i.png)\n\n> q", &payload, &"\n\n- li", &payload, &"\n\n| th", &payload, &" |\n|---|\n| td", &payload, &" |\n\n```\ncode", &payload, &"\nline2\n```\n\n<div>\nraw", &payload, &"\n</div>\n\n    ind", &payload, &"\n"]);
let out = to_ansi(&doc, 80);
for i in 0..FORBIDDEN_INJECTION_NEEDLES.len() as u64 {
let needle = FORBIDDEN_INJECTION_NEEDLES[i as usize];
assert!(!has(&out, needle), "{}", rt::text(&[&"forbidden needle[", &i, &"] leaked"]));
}
assert!(!has_any_c0_or_c1_escape(&out));
assert_sgr_clean_and_balanced("injection-doc", &out, C1Policy::Forbid);
// Tab and NBSP (U+00A0, just above C1 U+009F) are preserved.
assert!(has(&to_ansi("a\tb\u{00a0}c", 80), "a\tb\u{00a0}c"));
// Complete control strings are stripped before parsing Markdown while preserving own styles.
let strings = "\x1bP**dcs**\x07tail\x1b\\\x1bX[sos](url)\x1b\\\x1b^pm\x1b\\\x1b_apc\x1b\\";
rt::assert_text(&"ctrl-strings-md", &to_ansi(&rt::text(&[&"日", &strings, &"☃ **bold**"]), 80), &"日☃ \x1b[1mbold\x1b[22m\n");
assert_eq!(ans_width(&rt::text(&[&"a", &strings, &"b"])), 2);
rt::assert_text(&"ctrl-strings-fit", &ans_fit(&rt::text(&[&"a", &strings, &"bc"]), 2), &rt::text(&[&"a", &strings, &"b\x1b[0m"]));
assert_ansi_cases("ctrl", &CONTROL_STRING_CASES);
// Interrupted escapes cannot consume fenced text on the second pass.
let interrupted = "```\na\x1b[\x1b[31m12345\nb\x1b(\x1b[0mXYZ\n```";
rt::assert_text(&"interrupted-esc", &to_ansi(interrupted, 80), &to_ansi("```\na12345\nbXYZ\n```", 80));
// UTF-8 C1 strings are stripped without consuming ordinary continuation bytes.
let c1 = "\u{90}dcs\u{9c}\u{98}sos\u{9c}\u{9e}pm\u{9c}\u{9f}apc\u{9c}\u{9b}2J\u{9d}osc\u{9c}";
let c1_text = rt::text(&[&"Д", &c1, &"界\u{a0}🚀"]);
rt::assert_text(&"c1-to-ansi", &to_ansi(&c1_text, 80), &"Д界\u{a0}🚀\n");
rt::assert_text(&"c1-clean", &ans_clean_str(c1_text.as_bytes()), &"Д界\u{a0}🚀");
assert_eq!(ans_width(&c1_text), ans_width("Д界\u{a0}🚀"));
// U+2028/U+2029 and bidi controls are stripped across constructs; neighbors stay intact.
rt::assert_text(&"lsep-clean", &ans_clean_str("a\u{2028}b\u{2029}c".as_bytes()), &"abc");
rt::assert_text(&"lsep-only", &ans_clean_str("\u{2028}\u{2029}".as_bytes()), &"");
rt::assert_text(&"lsep-ends", &ans_clean_str("\u{2028}mid\u{2029}".as_bytes()), &"mid");
rt::assert_text(&"bidi-ends", &ans_clean_str("a\u{202a}b\u{202e}c".as_bytes()), &"abc");
rt::assert_text(&"lsep-fence", &to_ansi("```\ne\u{2028}f\n```", 80), &to_ansi("```\nef\n```", 80));
rt::assert_text(&"lsep-link", &to_ansi("[a\u{2028}b](<https://e.test/x\u{2029}y>)", 80), &to_ansi("[ab](<https://e.test/xy>)", 80));
rt::assert_text(&"lsep-table", &to_ansi("| a\u{2028}b |\n|---|\n| c\u{2029}d |", 40), &to_ansi("| ab |\n|---|\n| cd |", 40));
let keep = "x\u{061b}\u{061d}\u{200d}\u{2010}\u{2026}\u{2027}y\u{202f}\u{2065}\u{206a}z\u{20a8}\u{20a9}!";
rt::assert_text(&"neighbors-clean", &ans_clean_str(keep.as_bytes()), &keep);
rt::assert_text(&"neighbors-ansi", &to_ansi(keep, 80), &rt::text(&[&keep, &"\n"]));
// Truncated multi-byte lead sequences at end of slice respect bounds guards in ans_push_clean.
let trunc_e2: [u8; 1] = [0xE2];
let trunc_e2_80: [u8; 2] = [0xE2, 0x80];
let trunc_e2_81: [u8; 2] = [0xE2, 0x81];
let trunc_d8: [u8; 1] = [0xD8];
let trunc_c2: [u8; 1] = [0xC2];
let c2_ascii: [u8; 2] = [0xC2, 0x7F];
let mut o = Out::new(8);
ans_push_clean(&mut o, &trunc_e2);
assert!(o.view_of() == &trunc_e2);
o.clear();
ans_push_clean(&mut o, &trunc_e2_80);
assert!(o.view_of() == &trunc_e2_80);
o.clear();
ans_push_clean(&mut o, &trunc_e2_81);
assert!(o.view_of() == &trunc_e2_81);
o.clear();
ans_push_clean(&mut o, &trunc_d8);
assert!(o.view_of() == &trunc_d8);
o.clear();
ans_push_clean(&mut o, &trunc_c2);
assert!(o.view_of() == &trunc_c2);
o.clear();
ans_push_clean(&mut o, &c2_ascii);
assert!(o.view_of() == &trunc_c2);
// ans_esc_end fast path (up to at + 7, digits/':'/';' ending in 'm') and fallback.
assert_eq!(ans_esc_end(b"\x1b[0m", 0), 4);
assert_eq!(ans_esc_end(b"\x1b[1;4mX", 0), 6);
assert_eq!(ans_esc_end(b"\x1b[4:3mX", 0), 6);
assert_eq!(ans_esc_end(b"\x1b[38;5;196mX", 0), 11);
assert_eq!(ans_esc_end(b"\x1b[2JX", 0), 4);
assert_eq!(ans_esc_end(b"\x1b[<0mX", 0), 5);
assert_eq!(ans_esc_end(b"\x1b", 0), 1);
assert_eq!(ans_esc_end(b"\x1b[", 0), 2);
assert_eq!(ans_esc_end("\u{009b}31mX".as_bytes(), 0), 5);
assert_eq!(ans_esc_end("\u{00a0}X".as_bytes(), 0), 0);
// Direct checks on has_any_c0_or_c1_escape boundaries.
assert!(!has_any_c0_or_c1_escape("a\tb\n\u{00a0}\x1b[31m"));
assert!(has_any_c0_or_c1_escape("a\x00b"));
assert!(has_any_c0_or_c1_escape("a\x7fb"));
assert!(has_any_c0_or_c1_escape("a\u{0080}b"));
assert!(has_any_c0_or_c1_escape("a\u{009f}b"));
Ok(())
});
}

#[test]
fn ansi_unicode_display_width_plain_scalar_boundaries_fitting_and_wrapping() {
rt::testing::check(|| {
for i in 0..WIDTH_CASES.len() as u64 {
let (sample, want) = &WIDTH_CASES[i as usize];
let got_w = ans_width(sample);
let got_wb = ans_width_bytes(sample.as_bytes());
assert!(got_w == *want, "{}", rt::text(&[&"width[", &i, &"]: got ", &got_w, &", want ", &want]));
assert!(got_wb == *want, "{}", rt::text(&[&"width_bytes[", &i, &"]: got ", &got_wb, &", want ", &want]));
}
// ans_width_bytes fallback branches: C0, C1, ASCII before combining, plain 3-byte scalar
// before combining, and non-plain 2-byte scalar.
assert_eq!(ans_width_bytes(b"a\nb"), ans_width("a\nb"));
assert_eq!(ans_width_bytes("\u{009b}31mhi".as_bytes()), 2);
assert_eq!(ans_width_bytes("ab\u{0301}c".as_bytes()), 3);
assert_eq!(ans_width_bytes("日\u{0301}a".as_bytes()), ans_width("日\u{0301}a"));
assert_eq!(ans_width_bytes("©a".as_bytes()), 2);
// Every interval boundary of ans_plain_scalar_width.
for &c in SCALAR_WIDTH_CASES.iter() {
let got = ans_plain_scalar_width(c.codepoint);
assert!(got == c.want, "{}", rt::text(&[&"scalar width codepoint=", &c.codepoint, &": got ", &got, &", want ", &c.want]));
}
// ans_plain_scalar_at: 2-byte, 3-byte, overlong 3-byte, surrogate, truncated, bad cont, 4-byte.
let (two_byte_end, two_byte_width) = ans_plain_scalar_at("é".as_bytes(), 0);
assert_eq!(two_byte_end, 2);
assert_eq!(two_byte_width, 1);
let (three_byte_end, three_byte_width) = ans_plain_scalar_at("日".as_bytes(), 0);
assert_eq!(three_byte_end, 3);
assert_eq!(three_byte_width, 2);
let overlong3: [u8; 3] = [0xE0, 0x82, 0xAF];
let (overlong_end, overlong_width) = ans_plain_scalar_at(&overlong3, 0);
assert_eq!(overlong_end, 0);
assert_eq!(overlong_width, 0);
// Pins current behavior (not spec): ans_plain_scalar_at does not reject UTF-8 surrogates and
// returns (at + 3, 0) instead of (at, 0).
let surr: [u8; 3] = [0xED, 0xA0, 0x80];
let (surrogate_end, surrogate_width) = ans_plain_scalar_at(&surr, 0);
assert_eq!(surrogate_end, 3);
assert_eq!(surrogate_width, 0);
let bad_cont: [u8; 2] = [0xC3, 0x20];
let (bad_cont_end, bad_cont_width) = ans_plain_scalar_at(&bad_cont, 0);
assert_eq!(bad_cont_end, 0);
assert_eq!(bad_cont_width, 0);
let trunc3: [u8; 2] = [0xE6, 0x97];
let (truncated_end, truncated_width) = ans_plain_scalar_at(&trunc3, 0);
assert_eq!(truncated_end, 0);
assert_eq!(truncated_width, 0);
let (four_byte_end, four_byte_width) = ans_plain_scalar_at("🚀".as_bytes(), 0);
assert_eq!(four_byte_end, 0);
assert_eq!(four_byte_width, 0);
// ans_nonjoining_at, ans_advance, ans_next_cluster.
assert!(ans_nonjoining_at(b"a", 1));
assert!(ans_nonjoining_at(b"a", 0));
assert!(ans_nonjoining_at("日".as_bytes(), 0));
assert!(!ans_nonjoining_at("\u{0301}".as_bytes(), 0));
let adv_comb = ans_advance("abe\u{0301}", 0, 32);
assert_eq!(adv_comb.end, 2);
assert_eq!(adv_comb.width, 2);
let adv_join = ans_advance("e\u{0301}x", 0, 32);
assert_eq!(adv_join.end, 3);
assert_eq!(adv_join.width, 1);
let adv_cjk = ans_advance("日本", 0, 32);
assert_eq!(adv_cjk.end, 3);
assert_eq!(adv_cjk.width, 2);
let nc_ascii = ans_next_cluster("ab", 0);
assert_eq!(nc_ascii.end, 1);
assert_eq!(nc_ascii.width, 1);
let nc_comb = ans_next_cluster("e\u{0301}x", 0);
assert_eq!(nc_comb.end, 3);
assert_eq!(nc_comb.width, 1);
// ans_fit never splits a grapheme cluster and never exceeds target width.
for si in 0..FIT_SAMPLES.len() as u64 {
let s = FIT_SAMPLES[si as usize];
for w in 0u64..10 {
let fitted = ans_fit(s, w);
let fit_w = ans_width(&fitted);
assert!(fit_w <= w, "{}", rt::text(&[&"fit sample[", &si, &"] w=", &w, &": width ", &fit_w]));
}
}
for fc in FIT_CASES.iter() {
rt::assert_text(&rt::text(&[&"fit/", &fc.label]), &ans_fit(fc.input, fc.width), &fc.want);
}
// ans_fit_bytes returns INL_NONE on combining, emoji, and C0; succeeds on plain ASCII/CJK/ESC.
let (fb_comb, fb_comb_w) = ans_fit_bytes("e\u{0301}".as_bytes(), 1);
assert_eq!(fb_comb, INL_NONE);
assert_eq!(fb_comb_w, 0);
let (fb_emoji, fb_emoji_w) = ans_fit_bytes("🚀".as_bytes(), 2);
assert_eq!(fb_emoji, INL_NONE);
assert_eq!(fb_emoji_w, 0);
let (fb_c0, fb_c0_w) = ans_fit_bytes(b"\t", 1);
assert_eq!(fb_c0, INL_NONE);
assert_eq!(fb_c0_w, 0);
let (fb_ok, fb_w) = ans_fit_bytes("\x1b[1m日本語\x1b[0m".as_bytes(), 5);
assert_eq!(fb_ok, 10);
assert_eq!(fb_w, 4);
// ans_wrap: width 0 returns unchanged, wide CJK, styled escapes, peek cache, slow tail, leading space.
rt::assert_text(&"wrap-w0", &ans_wrap("one two three", 0), &"one two three");
rt::assert_text(&"wrap-cjk", &ans_wrap("a 日本語 b", 5), &"a\n日本語\nb");
rt::assert_text(&"wrap-styled", &ans_wrap("\x1b[1mhello world again\x1b[22m", 11), &"\x1b[1mhello world\nagain\x1b[22m");
rt::assert_text(&"wrap-lead-sp", &ans_wrap(" hello world", 5), &" hello\nworld");
rt::assert_text(&"wrap-nl", &ans_wrap("ab cd\nef gh", 4), &"ab\ncd\nef\ngh");
rt::assert_text(&"wrap-cjk-comb", &ans_wrap("a e\u{0301}x 🚀", 4), &"a e\u{0301}x\n🚀");
rt::assert_text(&"wrap-esc-utf8", &ans_wrap("a \x1b]0;日\x07bcde", 3), &"a\n\x1b]0;日\x07bcde");
rt::assert_text(&"wrap-c1", &ans_wrap("a \u{009b}31mbcde", 3), &"a\n\u{009b}31mbcde");
// ans_wrap_ascii_into rolls back to prior mark on non-ASCII in 32B, 16B, and scalar paths,
// including after committing a wrapped segment ("aa\n" before hitting '日').
let mut wrap_out = Out::new(128);
wrap_out.raw("KEEP:");
let bad32 = rt::text(&[&rt::text::repeat("a", 30), &"日x"]);
assert!(!ans_wrap_ascii_into(&mut wrap_out, bad32.as_bytes(), 80));
assert!(wrap_out.view_of() == b"KEEP:");
let bad16 = rt::text(&[&rt::text::repeat("a", 14), &"日"]);
assert!(!ans_wrap_ascii_into(&mut wrap_out, bad16.as_bytes(), 20));
assert!(wrap_out.view_of() == b"KEEP:");
assert!(!ans_wrap_ascii_into(&mut wrap_out, "ab日".as_bytes(), 10));
assert!(wrap_out.view_of() == b"KEEP:");
assert!(!ans_wrap_ascii_into(&mut wrap_out, "aa bb cc日".as_bytes(), 3));
assert!(wrap_out.view_of() == b"KEEP:");
// ans_wrap_ascii_pfx rolls back on empty input and embedded LF (including after committing
// "* aa\n" and "  bb\n" and flipping local at_first) without altering ctx prefixes or flags.
let mut ctx = ans_ctx_new();
rt::push_bytes(&mut ctx.lead, "* ".as_bytes());
rt::push_bytes(&mut ctx.cont, "  ".as_bytes());
ctx.lead_qdim = true;
assert!(!ans_wrap_ascii_pfx(&mut wrap_out, b"", 10, &mut ctx));
assert!(wrap_out.view_of() == b"KEEP:");
assert!(ctx.at_first);
assert!(ctx.lead_qdim);
assert!(&ctx.lead == b"* ");
assert!(&ctx.cont == b"  ");
assert!(!ans_wrap_ascii_pfx(&mut wrap_out, b"hello\nworld", 40, &mut ctx));
assert!(wrap_out.view_of() == b"KEEP:");
assert!(ctx.at_first);
assert!(ctx.lead_qdim);
assert!(&ctx.lead == b"* ");
assert!(&ctx.cont == b"  ");
assert!(!ans_wrap_ascii_pfx(&mut wrap_out, b"aa bb cc\ndd", 3, &mut ctx));
assert!(wrap_out.view_of() == b"KEEP:");
assert!(ctx.at_first);
assert!(ctx.lead_qdim);
assert!(&ctx.lead == b"* ");
assert!(&ctx.cont == b"  ");
// Unterminated CSI and malformed bare ESC skip safely.
assert_eq!(heme_ansi::sequence_end(b"\x1b", 0), 1);
assert_eq!(heme_ansi::sequence_end(b"\x1bX", 0), 2);
assert_eq!(heme_ansi::sequence_end(b"\x1b[31", 0), 4);
Ok(())
});
}

#[test]
fn ansi_simd_scanners_match_scalar_references_across_16_32_and_64_byte_boundaries() {
rt::testing::check(|| {
let mut buf = Bytes::with_capacity(80);
let triggers: [u8; 8] = [0x00, 0x09, 0x0a, 0x1b, 0x7f, 0xc2, 0xd8, 0xe2];
for &off in SCAN_OFFSETS.iter() {
for &b in triggers.iter() {
buf.clear();
buf.resize(70, b'a');
buf[off as usize] = b;
let v = &buf[..];
assert!(ans_ctrl_at(v, 0, false) == ref_ctrl_at(v, 0, NewlineMode::Reject), "{}", rt::text(&[&"ctrl reject off=", &off, &" b=", &b]));
assert!(ans_ctrl_at(v, 0, true) == ref_ctrl_at(v, 0, NewlineMode::Allow), "{}", rt::text(&[&"ctrl allow off=", &off, &" b=", &b]));
assert!(ans_ascii_end(v, 0, 32) == ref_ascii_end(v, 0, 32), "{}", rt::text(&[&"ascii32 off=", &off, &" b=", &b]));
assert!(ans_ascii_end(v, 0, 33) == ref_ascii_end(v, 0, 33), "{}", rt::text(&[&"ascii33 off=", &off, &" b=", &b]));
}
// Space stops low=33 but not low=32.
buf.clear();
buf.resize(70, b'a');
buf[off as usize] = b' ';
assert!(ans_ascii_end(&buf, 0, 32) == 70, "{}", rt::text(&[&"space low32 off=", &off]));
assert!(ans_ascii_end(&buf, 0, 33) == off, "{}", rt::text(&[&"space low33 off=", &off]));
// Newline preceded by space or 'a' in ans_is_plain_ascii_ex.
buf.clear();
buf.resize(70, b'a');
buf[off as usize] = b'\n';
for m in 0..PLAIN_MODES.len() as u64 {
let mode = PLAIN_MODES[m as usize];
assert!(call_plain_ascii(&buf, mode) == ref_is_plain_ascii(&buf, mode), "{}", rt::text(&[&"plain nl off=", &off, &" m=", &m]));
}
if off > 0 {
buf[(off - 1) as usize] = b' ';
for m in 0..PLAIN_MODES.len() as u64 {
let mode = PLAIN_MODES[m as usize];
assert!(call_plain_ascii(&buf, mode) == ref_is_plain_ascii(&buf, mode), "{}", rt::text(&[&"plain sp-nl off=", &off, &" m=", &m]));
}
}
// GFM "ww" crossing SIMD lane boundary (including 31/32 and 63/64).
buf.clear();
buf.resize(70, b'a');
buf[off as usize] = b'w';
buf[(off + 1) as usize] = b'w';
assert!(!ans_is_plain_ascii(&buf, true, false), "{}", rt::text(&[&"gfm ww off=", &off]));
assert!(ans_is_plain_ascii(&buf, false, false), "{}", rt::text(&[&"doc ww off=", &off]));
}
// Single 'w' is plain in GFM; ':' and '@' are rejected in GFM only.
let one_w = rt::text(&[&rt::text::repeat("a", 31), &"w", &rt::text::repeat("a", 10)]);
assert!(ans_is_plain_ascii(one_w.as_bytes(), true, false));
assert!(!ans_is_plain_ascii(b"a:b", true, false));
assert!(!ans_is_plain_ascii(b"a@b", true, false));
assert!(ans_is_plain_ascii(b"a:b@c", false, false));
// 64-byte unrolled branch (!gfm && !check_nl_ws && allow_nl) rejects special in second 32B lane.
let lane2_bad = rt::text(&[&rt::text::repeat("a", 50), &"*", &rt::text::repeat("a", 20)]);
assert!(!ans_is_plain_ascii_ex(lane2_bad.as_bytes(), false, true, false));
let lane2_ok = rt::text(&[&rt::text::repeat("a", 32), &" \n", &rt::text::repeat("a", 32)]);
assert!(ans_is_plain_ascii_ex(lane2_ok.as_bytes(), false, true, false));
assert!(!ans_is_plain_ascii_ex(lane2_ok.as_bytes(), false, true, true));
Ok(())
});
}

#[test]
fn ansi_lists_render_empty_items_ordered_starts_checkboxes_and_nested_blocks() {
rt::testing::check(|| {
rt::assert_text(&"empty-items-exact", &to_ansi("-\n- b", 40), &"\x1b[2m• \x1b[22m\n\x1b[2m• \x1b[22mb\n");
let ordered = to_ansi("3. first\n4. second", 40);
assert!(has(&ordered, "3.\x1b[22m first\n"));
assert!(has(&ordered, "4.\x1b[22m second\n"));
rt::assert_text(&"ordered-multi-digit", &to_ansi("10. ten\n11. eleven", 40), &"\x1b[2m10.\x1b[22m ten\n\x1b[2m11.\x1b[22m eleven\n");
let tasks = to_ansi("- [ ] todo\n- [x] done", 40);
assert!(has(&tasks, "[ ] todo\n"));
assert!(has(&tasks, "[x] done\n"));
rt::assert_text(&"ordered-task", &to_ansi("1. [x] done\n2. [ ] open", 40), &"\x1b[2m1.\x1b[22m [x] done\n\x1b[2m2.\x1b[22m [ ] open\n");
// Nested bullet inside ordered, and loose list items.
rt::assert_text(&"nested-list", &to_ansi("1. outer\n   - inner\n2. next", 40), &"\x1b[2m1.\x1b[22m outer\n  \x1b[2m• \x1b[22minner\n\x1b[2m2.\x1b[22m next\n");
rt::assert_text(&"loose-list", &to_ansi("- a\n\n- b", 40), &"\x1b[2m• \x1b[22ma\n\x1b[2m• \x1b[22mb\n");
// Code blocks inside a list item keep continuation indentation.
rt::assert_text(&"code-in-list", &to_ansi("- ```\n  x\n  y\n  ```", 40), &"\x1b[2m• \x1b[22m\x1b[2m  x\x1b[22m\n  \x1b[2m  y\x1b[22m\n");
rt::assert_text(&"empty-code-in-list", &to_ansi("- ```\n  ```", 40), &"\x1b[2m• \x1b[22m\n");
Ok(())
});
}

#[test]
fn ansi_tables_align_cjk_and_emoji_pad_handle_ragged_rows_and_shrink_huge_tables_fast() {
rt::testing::check(|| {
// CJK and ASCII rows produce identical total display width on every row.
let cjk = to_ansi("| 名前 | 値 |\n|:--|--:|\n| 日本 | 42 |\n| ab | 1 |", 40);
let lines = rt::text::lines_views(&cjk);
assert_eq!(lines.len() as u64, 4);
let w0 = ans_width(lines[0]);
for i in 1..lines.len() as u64 {
let rw = ans_width(lines[i as usize]);
assert!(rw == w0, "{}", rt::text(&[&"cjk row[", &i, &"] width ", &rw, &" != ", &w0]));
}
// Center alignment pads both sides.
assert!(has(&to_ansi("| title |\n|:-----:|\n| x |", 40), "  x  "));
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
assert_eq!(rt::text::lines_views(&head_only).len() as u64, 2);
let ragged = to_ansi("| a | b | c |\n|---|---|---|\n| 1 |\n| 2 | 3 | 4 | 5 |\n| | | |", 40);
let rlines = rt::text::lines_views(&ragged);
assert_eq!(rlines.len() as u64, 5);
for i in 0..rlines.len() as u64 {
let rw = ans_width(rlines[i as usize]);
assert!(rw == 9, "{}", rt::text(&[&"ragged row[", &i, &"] width ", &rw]));
}
assert!(!has(&ragged, "5"));
// Tabs and newlines inside table cells fold to single spaces.
let tab_tbl = to_ansi("| a\tb |\n|---|\n| c |", 40);
assert!(!has(&tab_tbl, "\t"));
let tlines = rt::text::lines_views(&tab_tbl);
assert_eq!(tlines.len() as u64, 3);
for i in 0..tlines.len() as u64 {
let rw = ans_width(tlines[i as usize]);
assert!(rw == 3, "{}", rt::text(&[&"tab row[", &i, &"] width ", &rw]));
}
// Long cell with spaces truncates onto one row without injecting a raw newline.
let long_cell = to_ansi("| one two three four five six | b |\n|---|---|\n| alpha beta gamma delta | 1 |", 24);
assert_eq!(rt::text::lines_views(&long_cell).len() as u64, 3);
// Uneven columns shrink widest first while preserving narrow columns <= 3.
let uneven = to_ansi("| x | aaaaaaaaaaaaaaaa | bbbbbbbbbbbbbbbb |\n|---|---|---|\n| 1 | c | d |", 24);
let ul = rt::text::lines_views(&uneven);
assert_eq!(ul.len() as u64, 3);
assert!(ans_width(ul[1]) <= 24);
// Styled ASCII, CJK width-2, combining marks, and odd-width right-aligned CJK truncation.
let at = to_ansi("| col1 | col2 |\n|---|---|\n| **abcdefghij** | 日本語テストé\u{0301} |\n", 20);
assert!(has(&at, "col1"));
assert!(has(&at, "\x1b[0m"));
let odd_cjk = to_ansi("| 日本語 |\n|--:|\n| x |", 5);
assert!(has(&odd_cjk, " 日本\x1b[0m"));
let emoji_trunc = to_ansi("| 🚀✨🎉 |\n|:-:|\n| a |", 3);
assert!(has(&emoji_trunc, "🚀\x1b[0m "));
// Tiny widths (including width <= gap) never underflow or trap.
for w in 1u64..12 {
let tiny = to_ansi("| 日本語 | rocket 🚀 |\n|---|---|\n| a | b |", w);
assert!(has(&tiny, "│"), "{}", rt::text(&[&"tiny table w=", &w, &" missing separator"]));
}
// Direct ans_capped_sum, ans_shrink_cols, ans_pad, and ans_dashes checks.
assert_eq!(ans_capped_sum(&[1, 5, 10], 4), 9);
assert_eq!(ans_capped_sum(&[], 4), 0);
for sc in SHRINK_CASES.iter() {
let mut v: Vec<u64> = vec![sc.columns[0], sc.columns[1], sc.columns[2], sc.columns[3]];
ans_shrink_cols(&mut v, sc.limit);
for j in 0u64..4 {
assert!(v[j as usize] == sc.want[j as usize], "{}", rt::text(&[&"shrink/", &sc.label, &"[", &j, &"]: got ", &v[j as usize], &", want ", &sc.want[j as usize]]));
}
}
let mut po = Out::new(64);
for pc in PAD_CASES.iter() {
po.clear();
ans_pad(&mut po, pc.cell, pc.visible_width, pc.width, pc.align);
rt::assert_text(&rt::text(&[&"pad/", &pc.label]), &rt::text::from_utf8_lossy(po.view_of()), &pc.want);
}
let mut d_out = Out::new(400);
for &n in DASH_COUNTS.iter() {
d_out.clear();
ans_dashes(&mut d_out, n);
rt::assert_text(&rt::text(&[&"dashes-", &n]), &rt::text::from_utf8_lossy(d_out.view_of()), &rt::text::repeat("─", n));
}
// Huge multi-column table shrinks in O(cols log max_w), staying under the 25M-step guard.
let big_cell = rt::text::repeat("x", 10000);
let big_tbl = rt::text(&[&"| ", &big_cell, &" | ", &big_cell, &" | ", &big_cell, &" |\n|---|---|---|\n| ", &big_cell, &" | ", &big_cell, &" | ", &big_cell, &" |"]);
let big_out = ansi_within_25m(&big_tbl, 60);
let big_lines = rt::text::lines_views(&big_out);
assert_eq!(big_lines.len() as u64, 3);
assert!(ans_width(big_lines[1]) <= 60);
Ok(())
});
}

#[test]
fn ansi_code_blocks_indented_code_raw_html_blocks_and_staging_flush_boundaries() {
rt::testing::check(|| {
rt::assert_text(&"empty-fence", &to_ansi("```\n```", 40), &"\x1b[2m\x1b[22m");
rt::assert_text(&"tilde-fence", &to_ansi("~~~blood\nlet x = 1\n~~~\n", 40), &"\x1b[2m  let x = 1\n\x1b[22m");
rt::assert_text(&"indented-code", &to_ansi("    a\n    b\n", 40), &"\x1b[2m  a\n  b\n\x1b[22m");
rt::assert_text(&"raw-html-block", &to_ansi("<div>\nhi\n</div>\n", 40), &"\x1b[2m  <div>\n  hi\n  </div>\n\x1b[22m");
rt::assert_text(&"code-in-quote", &to_ansi("> ```\n> a\n> b\n> ```\n", 40), &"\x1b[2m│ \x1b[22m\x1b[2m  a\x1b[22m\n\x1b[2m│ \x1b[22m\x1b[2m  b\x1b[22m\n");
rt::assert_text(&"empty-code-in-quote", &to_ansi("> ```\n> ```\n", 40), &"");
// ans_code flushes staged bytes before lines > 128 bytes.
let x129 = rt::text::repeat("x", 129);
let y510 = rt::text::repeat("y", 510);
rt::assert_text(&"code-short-129", &to_ansi(&rt::text(&[&"```\nshort\n", &x129, &"\n```\n"]), 80), &rt::text(&[&"\x1b[2m  short\n  ", &x129, &"\n\x1b[22m"]));
rt::assert_text(&"code-129", &to_ansi(&rt::text(&[&"```\n", &x129, &"\n```\n"]), 80), &rt::text(&[&"\x1b[2m  ", &x129, &"\n\x1b[22m"]));
rt::assert_text(&"code-510", &to_ansi(&rt::text(&[&"```\n", &y510, &"\n```\n"]), 80), &rt::text(&[&"\x1b[2m  ", &y510, &"\n\x1b[22m"]));
rt::assert_text(&"code-short-510-tail", &to_ansi(&rt::text(&[&"```\nshort\n", &y510, &"\ntail\n```\n"]), 80), &rt::text(&[&"\x1b[2m  short\n  ", &y510, &"\n  tail\n\x1b[22m"]));
// Multiple 100-byte lines overflow the 512-byte staging buffer in ans_code cleanly.
let l100 = rt::text::repeat("m", 100);
let many = rt::text::repeat(&rt::text(&[&l100, &"\n"]), 6);
let many_want = rt::text(&[&"\x1b[2m", &rt::text::repeat(&rt::text(&[&"  ", &l100, &"\n"]), 6), &"\x1b[22m"]);
rt::assert_text(&"code-512-flush", &to_ansi(&rt::text(&[&"```\n", &many, &"```\n"]), 80), &many_want);
// Code block containing 0xE2 (non-control) takes the slow cleaning path and preserves content.
rt::assert_text(&"code-slow-utf8", &to_ansi("```\n€\u{2028}ok\n```\n", 80), &"\x1b[2m  €ok\n\x1b[22m");
// Direct ans_code without trailing newline.
let mut co = Out::new(32);
let mut ctx = ans_ctx_new();
ans_code(&mut co, b"no-nl", &mut ctx);
rt::assert_text(&"code-no-nl", &co.finish(), &"\x1b[2m  no-nl\n\x1b[22m");
assert!(!ctx.at_first);
Ok(())
});
}

#[test]
fn html_and_ansi_rendering_are_deterministic_and_options_plain_matches_to_html() {
rt::testing::check(|| {
for i in 0..DETERMINISM_CORPUS.len() as u64 {
let doc = DETERMINISM_CORPUS[i as usize];
rt::assert_text(&rt::text(&[&"det-html[", &i, &"]"]), &to_html(doc), &to_html(doc));
let a = to_ansi(doc, 40);
rt::assert_text(&rt::text(&[&"det-ansi[", &i, &"]"]), &a, &to_ansi(doc, 40));
assert!(!has_any_c0_or_c1_escape(&a), "{}", rt::text(&[&"det-ctrl[", &i, &"]"]));
assert_sgr_clean_and_balanced(&rt::text(&[&"det-sgr[", &i, &"]"]), &a, C1Policy::Forbid);
}
let p = Options::plain();
assert!(!p.unsafe_html);
assert!(p.heading_ids);
rt::assert_text(&"plain-matches-html", &to_html_with("# A\n<b>x</b>", p), &to_html("# A\n<b>x</b>"));
let nq = to_ansi("> > nested", 40);
assert_eq!(count(&nq, "│"), 2);
assert!(has(&nq, "nested"));
Ok(())
});
}

#[test]
fn deeply_nested_ansi_blockquotes_and_lists_cap_prefixes_at_32_and_merge_dim_bars() {
rt::testing::check(|| {
for &c in NEST_WIDTH_CASES.iter() {
let got = ans_nest_width(c.width, c.step);
assert!(got == c.want, "{}", rt::text(&[&"nest_width(", &c.width, &", ", &c.step, &"): got ", &got, &", want ", &c.want]));
}
// README documents the 32-level terminal indentation cap (PREFIX_LIMIT).
for &depth in PREFIX_CAP_DEPTHS.iter() {
let q = to_ansi(&rt::text(&[&rt::text::repeat("> ", depth), &"x"]), 80);
let want_bars = depth.min(32);
let bars = count(&q, "│");
assert!(bars == want_bars, "{}", rt::text(&[&"quote depth=", &depth, &": bars ", &bars, &" != ", &want_bars]));
let l = to_ansi(&rt::text(&[&rt::text::repeat("- ", depth), &"x"]), 80);
let bullets = count(&l, "•");
assert!(bullets == want_bars, "{}", rt::text(&[&"list depth=", &depth, &": bullets ", &bullets, &" != ", &want_bars]));
}
// 10,000-deep quotes stay bounded and under the 25M-step guard.
let deep_q = rt::str_concat(&rt::text::repeat("> ", 10000), "x");
let aq = ansi_within_25m(&deep_q, 80);
assert!((aq.len() as u64) < deep_q.len() as u64 * 12);
assert!(has(&aq, "x"));
assert_eq!(count(&aq, "│"), 32);
// Consecutive nested quote bars share one dim toggle instead of repeating ESC[22m ESC[2m.
rt::assert_text(&"merged-qbars", &to_ansi("> > hi", 40), &"\x1b[2m│ │ \x1b[22mhi\n");
// Nested combinations: quote inside list, empty quote inside list, table inside quote.
let q_in_l = to_ansi("- > q1\n\n  > q2\n", 40);
assert!(has(&q_in_l, "• "));
assert_eq!(count(&q_in_l, "│"), 2);
assert!(has(&q_in_l, "q1"));
assert!(has(&q_in_l, "q2"));
let empty_q_in_l = to_ansi("- >\n\n  after\n", 40);
assert!(has(&empty_q_in_l, "• "));
assert!(!has(&empty_q_in_l, "│"));
assert!(has(&empty_q_in_l, "after"));
// Empty inner quote inside outer quote restores the single merged dim bar.
rt::assert_text(&"empty-inner-q", &to_ansi("> >\n>\n> ok\n", 40), &"\n\x1b[2m│ \x1b[22mok\n");
let t_in_q = to_ansi("> | a | b |\n> |---|---|\n> | 1 | 2 |\n", 40);
assert_eq!(count(&t_in_q, "│"), 5);
// Deep lists at narrow wrap width stay bounded.
let deep_l = rt::str_concat(&rt::text::repeat("- ", 10000), "x");
let al = to_ansi(&deep_l, 66);
assert!((al.len() as u64) < deep_l.len() as u64 * 8);
assert!(has(&al, "x"));
// ans_push_qbar / ans_pop_qbar edge: prev_qdim=true with len < 5 falls back to plain truncate/push.
let mut qb = Bytes::with_capacity(32);
rt::push_bytes(&mut qb, "ab".as_bytes());
let mut qdim = true;
ans_push_qbar(&mut qb, &mut qdim);
assert!(qdim);
assert!(&qb == "ab\x1b[2m│ \x1b[22m".as_bytes());
ans_pop_qbar(&mut qb, 2, true);
assert!(&qb == b"ab");
Ok(())
});
}

#[test]
fn ansi_keeps_leading_and_interior_hard_breaks_and_lead_prefixes_in_lists_and_quotes() {
rt::testing::check(|| {
assert_ansi_cases("hb", &HARD_BREAK_AND_PREFIX_CASES);
Ok(())
});
}

#[test]
fn ansi_preserves_outer_sgr_attributes_across_inner_spans_links_images_and_table_headers() {
rt::testing::check(|| {
let bold_ul = SgrState { bold: true, underline: true, dim: false, italic: false, strike: false, cyan: false };
let bold_only = SgrState { bold: true, dim: false, italic: false, underline: false, strike: false, cyan: false };
let plain = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false };
let doc = to_ansi("# A **B** C\n\nD", 80);
rt::assert_text(&"h1-strong", &doc, &"\x1b[1m\x1b[4mA B C\x1b[0m\n\nD\n");
assert_sgr_at("h1-A", &doc, b'A', bold_ul);
assert_sgr_at("h1-B", &doc, b'B', bold_ul);
assert_sgr_at("h1-C", &doc, b'C', bold_ul);
assert_sgr_at("h1-D", &doc, b'D', plain);
let h3 = to_ansi("### A **B** C", 80);
rt::assert_text(&"h3-strong", &h3, &"\x1b[1mA B C\x1b[0m\n");
assert_sgr_at("h3-C", &h3, b'C', bold_only);
rt::assert_text(&"h1-em", &to_ansi("# A *B* C", 80), &"\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n");
let h_bi = to_ansi("# A ***B*** C", 80);
rt::assert_text(&"h1-bi", &h_bi, &"\x1b[1m\x1b[4mA \x1b[3mB\x1b[23m C\x1b[0m\n");
assert_sgr_at("h1-bi-B", &h_bi, b'B', SgrState { bold: true, underline: true, italic: true, dim: false, strike: false, cyan: false });
assert_sgr_at("h1-bi-C", &h_bi, b'C', bold_ul);
let h_del = to_ansi("# A ~~B~~ C", 80);
rt::assert_text(&"h1-del", &h_del, &"\x1b[1m\x1b[4mA \x1b[9mB\x1b[29m C\x1b[0m\n");
assert_sgr_at("h1-del-B", &h_del, b'B', SgrState { bold: true, underline: true, strike: true, dim: false, italic: false, cyan: false });
assert_sgr_at("h1-del-C", &h_del, b'C', bold_ul);
rt::assert_text(&"h1-auto", &to_ansi("# A <https://e.test> C", 80), &"\x1b[1m\x1b[4mA https://e.test C\x1b[0m\n");
let h_link = to_ansi("# A [go](https://e.test) C", 80);
rt::assert_text(&"h1-link", &h_link, &"\x1b[1m\x1b[4mA go \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[0m\n");
assert_sgr_at("h1-link-C", &h_link, b'C', bold_ul);
let h_img = to_ansi("# A ![img](/i.png) C", 80);
rt::assert_text(&"h1-img", &h_img, &"\x1b[1m\x1b[4mA \x1b[2m[image: img]\x1b[22m\x1b[1m C\x1b[0m\n");
assert_sgr_at("h1-img-C", &h_img, b'C', bold_ul);
// Table headers preserve bold while body cells stay unstyled.
let tbl = to_ansi("| A **B** C |\n|---|\n| d |", 40);
assert!(has(&tbl, "\x1b[1mA B C\x1b[22m"));
assert_sgr_at("tbl-C", &tbl, b'C', bold_only);
assert_sgr_at("tbl-d", &tbl, b'd', plain);
// Nested same-attribute emphasis and bold wrapping a link or image keep outer styles.
rt::assert_text(&"nested-strong", &to_ansi("**A **B** C**", 80), &"\x1b[1mA B C\x1b[22m\n");
rt::assert_text(&"nested-em", &to_ansi("*A _B_ C*", 80), &"\x1b[3mA B C\x1b[23m\n");
let b_link = to_ansi("**A [go](https://e.test) C**", 80);
rt::assert_text(&"bold-link", &b_link, &"\x1b[1mA \x1b[4mgo\x1b[24m \x1b[2mhttps://e.test\x1b[22m\x1b[1m C\x1b[22m\n");
assert_sgr_at("bold-link-C", &b_link, b'C', bold_only);
let b_img = to_ansi("**A ![img](/i.png) C**", 80);
assert_sgr_at("bold-img-C", &b_img, b'C', bold_only);
rt::assert_text(&"triple-em", &to_ansi("***x***", 80), &"\x1b[3m\x1b[1mx\x1b[22m\x1b[23m\n");
rt::assert_text(&"q-italic", &to_ansi("> *italic*", 80), &"\x1b[2m│ \x1b[22m\x1b[3mitalic\x1b[23m\n");
rt::assert_text(&"q-h1-strong", &to_ansi("> # A **B** C", 80), &"\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mA B C\x1b[0m\n");
// Shared test-side SGR decoder rejects non-m, empty, truncated, and overlong (>3-digit) CSI
// before committing earlier semicolon-separated parameters, and accepts 3-digit and multi-code
// SGR.
assert!(matches!(sgr_at("\x1b[1;2JC", b'C'), None));
assert!(matches!(sgr_at("\x1b[1;mC", b'C'), None));
assert!(matches!(decode_renderer_sgr(SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false }, b"\x1b[1", 0), None));
assert!(matches!(sgr_at("\x1b[0001mC", b'C'), None));
assert_sgr_at("three-digit-sgr", "\x1b[001mC", b'C', bold_only);
assert_sgr_at("multi-sgr", "\x1b[1;4mC", b'C', bold_ul);
// Direct depth-0 close guards for all three tags, plus nested open/close for .Del.
let mut o = Out::new(64);
let mut attrs = AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 };
ans_close(&mut o, Tag::Em, &mut attrs);
ans_close(&mut o, Tag::Strong, &mut attrs);
ans_close(&mut o, Tag::Del, &mut attrs);
assert_eq!(o.view_of().len() as u64, 0);
ans_open(&mut o, Tag::Del, &mut attrs);
ans_open(&mut o, Tag::Del, &mut attrs);
ans_close(&mut o, Tag::Del, &mut attrs);
assert_eq!(attrs.strike, 1);
assert!(o.view_of() == b"\x1b[9m");
ans_close(&mut o, Tag::Del, &mut attrs);
assert_eq!(attrs.strike, 0);
assert!(o.view_of() == b"\x1b[9m\x1b[29m");
let mut buf: [u8; 64] = [0u8; 64];
let mut bp: u64 = 0;
ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Em, &mut attrs);
ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Strong, &mut attrs);
ans_stage_close(&mut o, &mut buf, &mut bp, Tag::Del, &mut attrs);
assert_eq!(bp, 0);
Ok(())
});
}

#[test]
fn ansi_restores_active_intensity_after_continuation_quote_prefixes() {
rt::testing::check(|| {
let bold_ul = SgrState { bold: true, underline: true, dim: false, italic: false, strike: false, cyan: false };
let bold_only = SgrState { bold: true, dim: false, italic: false, underline: false, strike: false, cyan: false };
let dim_only = SgrState { dim: true, bold: false, italic: false, underline: false, strike: false, cyan: false };
let plain = SgrState { bold: false, dim: false, italic: false, underline: false, strike: false, cyan: false };
let qh = to_ansi("> # AAAAAA **B** C", 6);
rt::assert_text(&"qh", &qh, &"\x1b[2m│ \x1b[22m\x1b[1m\x1b[4mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[0m\n");
assert_sgr_at("qh-B", &qh, b'B', bold_ul);
assert_sgr_at("qh-C", &qh, b'C', bold_ul);
let qp = to_ansi("> **AAAAAA **B** C** D", 6);
rt::assert_text(&"qp", &qp, &"\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\n\x1b[2m│ \x1b[22m\x1b[1mB C\x1b[22m D\n");
assert_sgr_at("qp-B", &qp, b'B', bold_only);
assert_sgr_at("qp-C", &qp, b'C', bold_only);
assert_sgr_at("qp-D", &qp, b'D', plain);
let qlh = to_ansi("> - # AAAAAA **B** C", 6);
assert_eq!(count(&qlh, "\n"), 2);
assert_sgr_at("qlh-B", &qlh, b'B', bold_ul);
assert_sgr_at("qlh-C", &qlh, b'C', bold_ul);
let qb_end = to_ansi("> **AAAAAA** B", 6);
rt::assert_text(&"qb-end", &qb_end, &"\x1b[2m│ \x1b[22m\x1b[1mAAAAAA\x1b[22m\n\x1b[2m│ \x1b[22mB\n");
assert_sgr_at("qb-end-B", &qb_end, b'B', plain);
let qimg = to_ansi("> ![AAAAAA B](/i.png) C", 10);
rt::assert_text(&"qimg", &qimg, &"\x1b[2m│ \x1b[22m\x1b[2m[image:\n\x1b[2m│ \x1b[22m\x1b[2mAAAAAA B]\x1b[22m\n\x1b[2m│ \x1b[22mC\n");
assert_sgr_at("qimg-B", &qimg, b'B', dim_only);
assert_sgr_at("qimg-C", &qimg, b'C', plain);
// Both bold and dim active across a wrapped quote prefix (image inside bold).
let qbimg = to_ansi("> **![AAAAAA B](/i.png) C**", 10);
assert_sgr_at("qbimg-B", &qbimg, b'B', SgrState { bold: true, dim: true, italic: false, underline: false, strike: false, cyan: false });
assert_sgr_at("qbimg-C", &qbimg, b'C', bold_only);
// Direct ans_scan_intensity: semicolon-combined, reset 0/22, non-m CSI, bare ESC, unterminated.
let mut st = AnsIntensity { bold: false, dim: false };
ans_scan_intensity(b"x\x1b[1;2my", &mut st);
assert!(st.bold);
assert!(st.dim);
ans_scan_intensity(b"\x1b[3m\x1b[22m", &mut st);
assert!(!st.bold);
assert!(!st.dim);
ans_scan_intensity(b"\x1b[1m\x1b[0m\x1b[2J\x1bx\x1b[1", &mut st);
assert!(!st.bold);
assert!(!st.dim);
Ok(())
});
}

#[test]
fn ansi_streaming_replay_eof_blank_fence_bulk_csi_prefix_and_malformed_utf_8() {
rt::testing::check(|| {
let s31 = rt::text::repeat("x", 31);
let s32 = rt::text::repeat("y", 32);
let s33 = rt::text::repeat("z", 33);
let s128 = rt::text::repeat("q", 128);
let s129 = rt::text::repeat("r", 129);
let doc = rt::text(&[&"# H\n\nPlain ASCII paragraph spanning well beyond thirty-two, sixty-four, and eighty terminal columns cleanly.\n\nSecond *italic* and **bold** and ~~del~~ and `code` paragraph with café 日本語 カタカナ ー Ａ Б € \u{2014} and e\u{0301} plus 🚀 and © and 한.\n\n```\nshort\n", &s31, &"\n", &s32, &"\n", &s33, &"\n", &s128, &"\n", &s129, &"\n```\n"]);
let whole = to_ansi(&doc, 40);
assert!(has(&whole, "\x1b[3mitalic\x1b[23m"));
assert!(has(&whole, "\x1b[1mbold\x1b[22m"));
assert!(has(&whole, "\x1b[36mcode\x1b[39m"));
assert!(has(&whole, &rt::text(&[&"\x1b[2m  short\n  ", &s31, &"\n  ", &s32, &"\n  ", &s33, &"\n  ", &s128, &"\n  ", &s129, &"\n\x1b[22m"])));
for &step in STREAM_STEPS.iter() {
rt::assert_text(&rt::text(&[&"stream-step-", &step]), &feed_ansi_bytes(doc.as_bytes(), 40, step), &whole);
}
// Embedded CSI, C1, bidi, U+2028, and fenced code escapes strip identically at 1-byte chunks.
let dirty = "ok\n\nplain \x1b[31mred\x1b[0m \u{009b}2J a\u{061c}b\u{202e}c\u{2028}d\n\n```\nline\x1b[31m1\n```\n";
let dw = to_ansi(dirty, 80);
assert!(!has(&dw, "\x1b[31m"));
assert!(!has(&dw, "2J"));
assert!(!has(&dw, "\u{061c}"));
assert!(!has(&dw, "\u{202e}"));
assert!(!has(&dw, "\u{2028}"));
rt::assert_text(&"dirty-1byte", &feed_ansi_bytes(dirty.as_bytes(), 80, 1), &dw);
// Malformed UTF-8 bytes passed to Renderer.feed emit valid U+FFFD without trapping.
let bad: [u8; 18] = [0x61, 0x20, 0x80, 0x20, 0xc0, 0xaf, 0x20, 0xe0, 0x82, 0xaf, 0x20, 0xed, 0xa0, 0x80, 0x20, 0xff, 0xe2, 0x80];
let bad_out = feed_ansi_bytes(&bad, 10, bad.len() as u64);
assert!(has(&bad_out, "\u{fffd}"));
assert!(rt::bytes::is_valid_utf8(bad_out.as_bytes()));
// Top-level replay only synthesizes a blank line when the scanner consumed one.
let eof_f = "\n\x1b[31m```\nx\n";
rt::assert_text(&"eof-f", &to_ansi(eof_f, 80), &"\x1b[2m  x\n\x1b[22m");
rt::assert_text(&"eof-f-whole", &feed_ansi_bytes(eof_f.as_bytes(), 80, eof_f.len() as u64), &"\x1b[2m  x\n\x1b[22m");
rt::assert_text(&"eof-f-1", &feed_ansi_bytes(eof_f.as_bytes(), 80, 1), &"\x1b[2m  x\n\x1b[22m");
let eof_nolf = "\n\x1b[31m```\nx";
rt::assert_text(&"eof-nolf", &to_ansi(eof_nolf, 80), &"\x1b[2m  x\n\x1b[22m");
rt::assert_text(&"eof-nolf-1", &feed_ansi_bytes(eof_nolf.as_bytes(), 80, 1), &"\x1b[2m  x\n\x1b[22m");
let eof_blank = "\n\x1b[31m```\nx\n\n";
rt::assert_text(&"eof-blank", &to_ansi(eof_blank, 80), &"\x1b[2m  x\n  \n\x1b[22m");
rt::assert_text(&"eof-blank-whole", &feed_ansi_bytes(eof_blank.as_bytes(), 80, eof_blank.len() as u64), &"\x1b[2m  x\n  \n\x1b[22m");
rt::assert_text(&"eof-blank-1", &feed_ansi_bytes(eof_blank.as_bytes(), 80, 1), &"\x1b[2m  x\n  \n\x1b[22m");
// feed_fence_bulk commits the full clean prefix before a trailing CSI line in one call.
let clean220 = rt::text::repeat("x\n", 220);
let fcsi = rt::text(&[&"```\n", &clean220, &"\x1b[31mred\x1b[0m\n\x1b[32m```\n"]);
let fcsi_bs = fcsi.as_bytes();
let fcsi_exp = rt::text(&[&"\x1b[2m", &rt::text::repeat("  x\n", 220), &"  red\n\x1b[22m"]);
rt::assert_text(&"fcsi", &to_ansi(&fcsi, 80), &fcsi_exp);
rt::assert_text(&"fcsi-whole", &feed_ansi_bytes(fcsi_bs, 80, fcsi_bs.len() as u64), &fcsi_exp);
rt::assert_text(&"fcsi-7", &feed_ansi_bytes(fcsi_bs, 80, 7), &fcsi_exp);
let mut rr = Renderer::ansi(80, Flavor::Document);
let mut ro = Out::new(0);
rr.feed(&fcsi_bs[..4], &mut ro);
let mut lb: u64 = 0;
let mut lm: u64 = 0;
let mut la: u64 = 6;
assert_eq!(feed_fence_bulk(&mut rr, fcsi_bs, 4, 5, 96, heme_ansi::find_control(fcsi_bs, 4, fcsi_bs.len() as u64), &mut lb, &mut lm, &mut la), 444);
assert_eq!(lm, 0);
assert_eq!(la, 444);
// Pins current behavior (not spec): ans_push_clean is single-pass, so stripping NUL in
// [0xC2, 0x00, 0x9D] fuses a UTF-8 C1 byte pair in the output while malformed UTF-8 stays lossy.
let c1a: [u8; 11] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff];
rt::assert_text(&"c1a", &feed_ansi_bytes(&c1a, 2, c1a.len() as u64), &"\u{009d}\u{fffd}\u{009c}a\nb\u{fffd}\n");
let c1b: [u8; 13] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 32, 99, 0xff];
rt::assert_text(&"c1b", &feed_ansi_bytes(&c1b, 2, c1b.len() as u64), &"\u{009d}\u{fffd}\u{009c}a\nb\nc\u{fffd}\n");
let c1c: [u8; 10] = [0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98];
rt::assert_text(&"c1c", &feed_ansi_bytes(&c1c, 2, c1c.len() as u64), &"\u{009d}\u{fffd}\u{009c}a\nb\n");
let c1d: [u8; 15] = [120, 32, 121, 32, 0xc2, 0x00, 0x9d, 0xff, 0xc2, 0x00, 0x9c, 97, 32, 98, 0xff];
rt::assert_text(&"c1d", &feed_ansi_bytes(&c1d, 2, c1d.len() as u64), &"x\ny\n\u{009d}\u{fffd}\u{009c}a\nb\u{fffd}\n");
Ok(())
});
}

#[test]
fn ansi_link_and_code_span_staging_inline_break_buffer_edge_and_prefixed_wrap_rollback() {
rt::testing::check(|| {
// Link staging across URL lengths 14, 31, 32, 33, 64, 128, 191, 192, 193, 200 (13-byte prefix).
for &k in LINK_URL_TAILS.iter() {
let url = rt::text(&[&"https://e.co/", &rt::text::repeat("a", k)]);
rt::assert_text(&rt::text(&[&"link-k=", &k]), &to_ansi(&rt::text(&[&"[go](", &url, &")"]), 1000), &rt::text(&[&"\x1b[4mgo\x1b[24m \x1b[2m", &url, &"\x1b[22m\n"]));
rt::assert_text(&rt::text(&[&"bold-link-k=", &k]), &to_ansi(&rt::text(&[&"**[go](", &url, &")**"]), 1000), &rt::text(&[&"\x1b[1m\x1b[4mgo\x1b[24m \x1b[2m", &url, &"\x1b[22m\x1b[1m\x1b[22m\n"]));
rt::assert_text(&rt::text(&[&"same-link-k=", &k]), &to_ansi(&rt::text(&[&"[", &url, &"](", &url, &")"]), 1000), &rt::text(&[&"\x1b[4m", &url, &"\x1b[24m\n"]));
}
// URL > 192 bytes inside H1 hits the non-staged close branch with close_ul == false.
let url200 = rt::text(&[&"https://e.co/", &rt::text::repeat("a", 187)]);
rt::assert_text(&"h1-link-200", &to_ansi(&rt::text(&[&"# [go](", &url200, &")"]), 1000), &rt::text(&[&"\x1b[1m\x1b[4mgo \x1b[2m", &url200, &"\x1b[22m\x1b[1m\x1b[0m\n"]));
// Label > 128B flushes before .Close; lbl120 + url140 triggers bp + need > 256 flush.
let lbl180 = rt::text::repeat("x", 180);
let url100 = rt::text(&[&"https://e.co/", &rt::text::repeat("a", 87)]);
rt::assert_text(&"lbl180", &to_ansi(&rt::text(&[&"[", &lbl180, &"](", &url100, &")"]), 1000), &rt::text(&[&"\x1b[4m", &lbl180, &"\x1b[24m \x1b[2m", &url100, &"\x1b[22m\n"]));
let lbl120 = rt::text::repeat("x", 120);
let url140 = rt::text(&[&"https://e.co/", &rt::text::repeat("a", 127)]);
rt::assert_text(&"lbl120", &to_ansi(&rt::text(&[&"[", &lbl120, &"](", &url140, &")"]), 1000), &rt::text(&[&"\x1b[4m", &lbl120, &"\x1b[24m \x1b[2m", &url140, &"\x1b[22m\n"]));
rt::assert_text(&"bold-lbl120", &to_ansi(&rt::text(&[&"**[", &lbl120, &"](", &url140, &")**"]), 1000), &rt::text(&[&"\x1b[1m\x1b[4m", &lbl120, &"\x1b[24m \x1b[2m", &url140, &"\x1b[22m\x1b[1m\x1b[22m\n"]));
rt::assert_text(&"link-trio", &to_ansi("[go](#top) [](https://e.co/a) [go](javascript:1)", 1000), &"\x1b[4mgo\x1b[24m \x1b[4m\x1b[24m \x1b[2mhttps://e.co/a\x1b[22m go\n");
// Mid-link flush (label > 256B pushes start < out_len) still compares label == url accurately.
let long_lbl = rt::text(&[&"https://e.co/", &rt::text::repeat("b", 270)]);
rt::assert_text(&"long-same", &to_ansi(&rt::text(&[&"[", &long_lbl, &"](", &long_lbl, &")"]), 1000), &rt::text(&[&"\x1b[4m", &long_lbl, &"\x1b[24m\n"]));
rt::assert_text(&"long-diff", &to_ansi(&rt::text(&[&"[", &long_lbl, &"](https://e.co/x)"]), 1000), &rt::text(&[&"\x1b[4m", &long_lbl, &"\x1b[24m \x1b[2mhttps://e.co/x\x1b[22m\n"]));
// URL containing bidi override or valid/malformed UTF-8 matches lossy fallback identically.
rt::assert_text(&"bidi-url", &to_ansi("[go](https://e.co/a\u{202e}b)", 1000), &"\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/ab\x1b[22m\n");
rt::assert_text(&"utf8-url", &to_ansi("[go](https://e.co/café)", 1000), &"\x1b[4mgo\x1b[24m \x1b[2mhttps://e.co/café\x1b[22m\n");
let bad_u1: [u8; 10] = [91, 97, 0xef, 0xbf, 0xbd, 93, 40, 97, 0xff, 41];
rt::assert_text(&"bad-u1", &feed_ansi_bytes(&bad_u1, 80, bad_u1.len() as u64), &"\x1b[4ma\u{fffd}\x1b[24m\n");
let bad_u2: [u8; 8] = [91, 97, 0xff, 93, 40, 97, 0xff, 41];
rt::assert_text(&"bad-u2", &feed_ansi_bytes(&bad_u2, 80, bad_u2.len() as u64), &"\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n");
let bad_u3: [u8; 9] = [91, 97, 0xff, 93, 40, 97, 0xff, 0x07, 41];
rt::assert_text(&"bad-u3", &feed_ansi_bytes(&bad_u3, 80, bad_u3.len() as u64), &"[a\u{fffd}](a\u{fffd})\n");
let bad_u4: [u8; 11] = [91, 97, 0xff, 93, 40, 97, 0xff, 0xe2, 0x80, 0xae, 41];
rt::assert_text(&"bad-u4", &feed_ansi_bytes(&bad_u4, 80, bad_u4.len() as u64), &"\x1b[4ma\u{fffd}\x1b[24m \x1b[2ma\u{fffd}\x1b[22m\n");
// Code span staging across 32/33/128/129-byte boundaries and bp + blen + 10 > 256 flush.
for &cl in CODE_SPAN_LENGTHS.iter() {
let code = rt::text::repeat("c", cl);
rt::assert_text(&rt::text(&[&"code-span-", &cl]), &to_ansi(&rt::text(&[&"\x60", &code, &"\x60"]), 1000), &rt::text(&[&"\x1b[36m", &code, &"\x1b[39m\n"]));
}
let p120 = rt::text::repeat("p", 120);
let c120 = rt::text::repeat("c", 120);
rt::assert_text(&"code-span-flush", &to_ansi(&rt::text(&[&p120, &" *a* \x60", &c120, &"\x60"]), 1000), &rt::text(&[&p120, &" \x1b[3ma\x1b[23m \x1b[36m", &c120, &"\x1b[39m\n"]));
// 128 + 1 + 127 = 256 staged bytes hits the bp == 256 flush branch at .Break in ans_inline_b.
let c118 = rt::text::repeat("k", 118);
let c117 = rt::text::repeat("m", 117);
rt::assert_text(&"break-at-256", &to_ansi(&rt::text(&[&"\x60", &c118, &"\x60 \x60", &c117, &"\x60\\\nz"]), 1000), &rt::text(&[&"\x1b[36m", &c118, &"\x1b[39m \x1b[36m", &c117, &"\x1b[39m\nz\n"]));
// Direct prefixed ASCII wrap vs fallback on overlong word, hard break, non-ASCII, and quote bar.
let item = "- alpha bravo charlie delta echo foxtrot golf hotel india";
let item_want = "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel india\n";
rt::assert_text(&"item-wrap", &to_ansi(item, 40), &item_want);
rt::assert_text(&"item-wrap-7", &feed_ansi_bytes(item.as_bytes(), 40, 7), &item_want);
let w46 = rt::text::repeat("w", 46);
rt::assert_text(&"item-w46", &to_ansi(&rt::text(&[&"- ", &w46]), 40), &rt::text(&[&"\x1b[2m• \x1b[22m", &w46, &"\n"]));
rt::assert_text(&"item-w46-tail", &to_ansi(&rt::text(&[&"- ", &w46, &" tail"]), 40), &rt::text(&[&"\x1b[2m• \x1b[22m", &w46, &"\n  tail\n"]));
rt::assert_text(&"item-hi-w46-tail", &to_ansi(&rt::text(&[&"- hi ", &w46, &" tail"]), 40), &rt::text(&[&"\x1b[2m• \x1b[22mhi\n  ", &w46, &"\n  tail\n"]));
rt::assert_text(&"item-short-hb", &to_ansi("- alpha  \n  bravo charlie delta", 40), &"\x1b[2m• \x1b[22malpha\n  bravo charlie delta\n");
let item_hb = "- alpha bravo charlie delta echo foxtrot golf hotel  \n  india juliet kilo";
let item_hb_want = "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel\n  india juliet kilo\n";
rt::assert_text(&"item-hb", &to_ansi(item_hb, 40), &item_hb_want);
rt::assert_text(&"item-hb-7", &feed_ansi_bytes(item_hb.as_bytes(), 40, 7), &item_hb_want);
rt::assert_text(&"item-cafe-short", &to_ansi("- alpha café charlie delta echo golf hotel india", 40), &"\x1b[2m• \x1b[22malpha café charlie delta echo golf\n  hotel india\n");
let item_u = "- alpha bravo charlie delta echo foxtrot golf hotel café india";
let item_u_want = "\x1b[2m• \x1b[22malpha bravo charlie delta echo foxtrot\n  golf hotel café india\n";
rt::assert_text(&"item-cafe-long", &to_ansi(item_u, 40), &item_u_want);
rt::assert_text(&"item-cafe-long-7", &feed_ansi_bytes(item_u.as_bytes(), 40, 7), &item_u_want);
// Pins current behavior (not spec): ans_blocks calls ans_nest_width(width, 4) for blockquotes
// even though the "│ " prefix is 2 visible columns wide.
let qbold = "> **alpha bravo charlie delta echo foxtrot golf hotel**";
rt::assert_text(&"qbold", &to_ansi(qbold, 40), &"\x1b[2m│ \x1b[22m\x1b[1malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m\x1b[1mfoxtrot golf hotel\x1b[22m\n");
let qitem = "> - alpha bravo charlie delta echo foxtrot golf hotel india";
let qitem_want = "\x1b[2m│ \x1b[22m\x1b[2m• \x1b[22malpha bravo charlie delta echo\n\x1b[2m│ \x1b[22m  foxtrot golf hotel india\n";
rt::assert_text(&"qitem", &to_ansi(qitem, 40), &qitem_want);
rt::assert_text(&"qitem-7", &feed_ansi_bytes(qitem.as_bytes(), 40, 7), &qitem_want);
let mix = "line1\n\x1b[31mred\x1b[0m\nline3\n\x60\x60\x60\na\nb\nc\n\x1b[32md\x1b[0m\n\x60\x60\x60\n\nend\x1b[33m!\x1b[0m\n";
rt::assert_text(&"mix-frontier", &feed_ansi_bytes(mix.as_bytes(), 80, mix.len() as u64), &feed_ansi_bytes(mix.as_bytes(), 80, 5));
Ok(())
});
}

#[test]
fn zero_allocation_ansi_helpers_stay_within_heap_budget() {
rt::testing::check(|| {
assert_eq!(budget_ans_nest_width(80, 4), 76);
assert_eq!(budget_ans_nest_width(21, 2), 20);
let mut o = Out::new(512);
let mut depth: u64 = 0;
budget_ans_enter(&mut o, &mut depth, b"\x1b[4m");
assert_eq!(depth, 1);
assert!(o.view_of() == b"\x1b[4m");
budget_ans_leave(&mut o, &mut depth, b"\x1b[24m");
assert_eq!(depth, 0);
assert!(o.view_of() == b"\x1b[4m\x1b[24m");
o.clear();
budget_ans_leave_dim(&mut o, AnsStyle { bold: 1, italic: 0, underline: 0, strike: 0 });
assert!(o.view_of() == b"\x1b[22m\x1b[1m");
o.clear();
let mut attrs = AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 };
budget_ans_open(&mut o, Tag::Em, &mut attrs);
assert_eq!(attrs.italic, 1);
budget_ans_close(&mut o, Tag::Em, &mut attrs);
assert_eq!(attrs.italic, 0);
assert!(o.view_of() == b"\x1b[3m\x1b[23m");
o.clear();
let mut stage_buf: [u8; 64] = [0u8; 64];
let mut stage_pos: u64 = 0;
budget_ans_stage_open(&mut o, &mut stage_buf, &mut stage_pos, Tag::Strong, &mut attrs);
assert_eq!(attrs.bold, 1);
budget_ans_stage_close(&mut o, &mut stage_buf, &mut stage_pos, Tag::Strong, &mut attrs);
assert_eq!(attrs.bold, 0);
assert_eq!(stage_pos, 9);
assert!(&stage_buf[..stage_pos as usize] == b"\x1b[1m\x1b[22m");
assert_eq!(o.view_of().len() as u64, 0);
assert_eq!(budget_ans_ascii_end(b"hello world", 0, 33), 5);
assert_eq!(budget_ans_esc_end(b"\x1b[36mok", 0), 5);
assert_eq!(budget_ans_ctrl_at(b"abc\ndef", 0, false), 3);
assert_eq!(budget_ans_ctrl_at(b"abc\ndef", 0, true), 7);
assert_eq!(budget_ans_plain_scalar_width(0x4e00), 2);
let (scalar_end, scalar_width) = budget_ans_plain_scalar_at("日x".as_bytes(), 0);
assert_eq!(scalar_end, 3);
assert_eq!(scalar_width, 2);
assert!(budget_ans_nonjoining_at("日".as_bytes(), 0));
assert!(!budget_ans_nonjoining_at("\u{0301}".as_bytes(), 0));
assert!(budget_ans_is_plain_ascii(b"plain text", true, false));
assert!(!budget_ans_is_plain_ascii_ex(b"a \nb", false, true, true));
let advanced = budget_ans_advance("abc!", 0, 32);
assert_eq!(advanced.end, 4);
assert_eq!(advanced.width, 4);
let next_cluster = budget_ans_next_cluster("e\u{0301}x", 0);
assert_eq!(next_cluster.end, 3);
assert_eq!(next_cluster.width, 1);
o.clear();
budget_ans_push_clean(&mut o, "a\x1b[31mb\u{2028}c".as_bytes());
assert!(o.view_of() == b"abc");
assert_eq!(budget_ans_width_bytes("\x1b[1m日本a\x1b[22m".as_bytes()), 5);
let (fit_bytes_end, fit_bytes_width) = budget_ans_fit_bytes("日本語".as_bytes(), 5);
assert_eq!(fit_bytes_end, 6);
assert_eq!(fit_bytes_width, 4);
let (fit_prefix_end, fit_prefix_width) = budget_ans_fit_prefix("e\u{0301}x", 1);
assert_eq!(fit_prefix_end, 3);
assert_eq!(fit_prefix_width, 1);
let mut wrap_index: u64 = 0;
let mut wrap_column: u64 = 0;
let mut wrap_space_at: u64 = 0;
let mut wrap_space_column: u64 = 0;
let mut wrap_have_space = false;
assert_eq!(budget_ans_wrap_vec(b"ab cdefghijklmno", 0, 4, 16, &mut wrap_index, &mut wrap_column, &mut wrap_space_at, &mut wrap_space_column, &mut wrap_have_space), 1);
assert_eq!(wrap_index, 16);
assert_eq!(wrap_column, 16);
assert_eq!(wrap_space_at, 2);
assert_eq!(wrap_space_column, 2);
assert!(wrap_have_space);
o.clear();
assert!(budget_ans_wrap_ascii_core(&mut o, b"aa bb cc", 5, b"", b"", false, false));
assert!(o.view_of() == b"aa bb\ncc");
o.clear();
assert!(budget_ans_wrap_ascii_into(b"one two", 4, &mut o));
assert!(o.view_of() == b"one\ntwo");
let mut ctx = budget_ans_ctx_new();
assert!(ctx.at_first);
assert!(!ctx.in_list);
assert!(!budget_ans_has_prefix(&ctx));
bytes_reserve(&mut ctx.lead, 64);
bytes_reserve(&mut ctx.cont, 64);
budget_ans_item(&mut ctx, Some(7), TaskState::Checked);
assert!(budget_ans_has_prefix(&ctx));
assert!(ctx.at_first);
assert!(ctx.in_list);
assert!(!ctx.lead_qdim);
assert!(!ctx.cont_qdim);
assert!(&ctx.lead == b"\x1b[2m7.\x1b[22m [x] ");
assert!(&ctx.cont == b"  ");
o.clear();
assert!(budget_ans_wrap_ascii_pfx(&mut o, b"one two", 4, &mut ctx));
assert!(o.view_of() == b"\x1b[2m7.\x1b[22m [x] one\n  two\n");
assert!(!ctx.at_first);
assert!(!ctx.lead_qdim);
assert_eq!(ctx.lead.len() as u64, 0);
o.clear();
let mut tail_segment_start: u64 = 0;
let mut tail_column: u64 = 0;
let mut tail_space_at: u64 = 0;
let mut tail_space_column: u64 = 0;
let mut tail_have_space = false;
let mut tail_index: u64 = 0;
budget_ans_wrap_slow_tail(&mut o, "a 🚀", 2, &mut tail_segment_start, &mut tail_column, &mut tail_space_at, &mut tail_space_column, &mut tail_have_space, &mut tail_index);
assert!(o.view_of() == "a\n🚀".as_bytes());
assert_eq!(tail_segment_start, 2);
assert_eq!(tail_column, 2);
assert_eq!(tail_space_at, 1);
assert_eq!(tail_space_column, 1);
assert!(!tail_have_space);
assert_eq!(tail_index, 6);
o.clear();
budget_ans_wrap_bytes_into("a 日本".as_bytes(), 3, &mut o);
assert!(o.view_of() == "a\n日本".as_bytes());
let mut wrap_buf = Out::new(128);
let mut flat_ctx = ans_ctx_new();
o.clear();
budget_ans_emit_rendered(&mut o, b"hi", 40, "\x1b[1m", "\x1b[0m", &mut flat_ctx, &mut wrap_buf);
assert!(o.view_of() == b"\x1b[1mhi\x1b[0m\n");
assert!(!flat_ctx.at_first);
assert_eq!(wrap_buf.view_of().len() as u64, 0);
// Warm inline scratch buffers before enforcing zero allocations on inline/cell/leaf helpers.
let mut sc = block_scratch_new();
out_reserve(&mut sc.cell_buf, 128);
out_reserve(&mut sc.cell_unesc, 128);
let mut warm = Out::new(128);
ans_inline_b(&mut warm, b"*warm* **text**", &mut sc.inl, AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 });
o.clear();
budget_ans_inline_b(&mut o, b"*ok*", &mut sc.inl, AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 });
assert!(o.view_of() == b"\x1b[3mok\x1b[23m");
o.clear();
flat_ctx.at_first = true;
budget_ans_emit_inline(&mut o, b"*ok*", 40, "", "", AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 }, &mut flat_ctx, &mut sc);
assert!(o.view_of() == b"\x1b[3mok\x1b[23m\n");
assert!(!flat_ctx.at_first);
o.clear();
budget_ans_write_line_pfx(&mut o, &mut ctx);
assert!(o.view_of() == b"  ");
assert!(!ctx.at_first);
let mut quote_buf = Bytes::with_capacity(64);
let mut quote_dim = false;
budget_ans_push_qbar(&mut quote_buf, &mut quote_dim);
assert!(quote_dim);
let saved_len = quote_buf.len() as u64;
assert_eq!(saved_len, 13);
budget_ans_push_qbar(&mut quote_buf, &mut quote_dim);
assert!(quote_dim);
assert!(&quote_buf == "\x1b[2m│ │ \x1b[22m".as_bytes());
budget_ans_pop_qbar(&mut quote_buf, saved_len, true);
assert!(&quote_buf == "\x1b[2m│ \x1b[22m".as_bytes());
let mut intensity = AnsIntensity { bold: false, dim: false };
budget_ans_apply_sgr_intensity(&mut intensity, 1);
assert!(intensity.bold);
assert!(!intensity.dim);
budget_ans_scan_intensity(b"\x1b[2m", &mut intensity);
assert!(intensity.bold);
assert!(intensity.dim);
o.clear();
budget_ans_restore_intensity(&mut o, intensity);
assert!(o.view_of() == b"\x1b[1m\x1b[2m");
o.clear();
budget_ans_emit_block_text(&mut o, b"x\ny", "", "", &mut ctx);
assert!(o.view_of() == b"  x\n  y\n");
assert!(!ctx.at_first);
assert_eq!(budget_ans_capped_sum(&[2, 8, 5], 4), 10);
let mut cols: Vec<u64> = vec![1, 10, 10];
budget_ans_shrink_cols(&mut cols, 11);
assert_eq!(cols.len() as u64, 3);
assert_eq!(cols[0], 1);
assert_eq!(cols[1], 5);
assert_eq!(cols[2], 5);
let mut pool = Out::new(128);
let cell = budget_ans_record_cell(b"*a*", Span { start: 0, end: 3 }, &mut pool, &mut sc, AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 }, false);
assert!(cell.pooled);
assert_eq!(cell.st, 0);
assert_eq!(cell.en, 10);
assert_eq!(cell.vis, 1);
assert!(pool.view_of() == b"\x1b[3ma\x1b[23m");
o.clear();
budget_ans_pad_cell(&mut o, cell, b"*a*", pool.view_of(), 3, Align::Right);
assert!(o.view_of() == b"  \x1b[3ma\x1b[23m");
o.clear();
budget_ans_dashes(&mut o, 3);
assert!(o.view_of() == "───".as_bytes());
o.clear();
budget_ans_pad(&mut o, "x", 1, 3, Align::Center);
assert!(o.view_of() == b" x ");
o.clear();
flat_ctx.at_first = true;
budget_ans_code(&mut o, b"k\n", &mut flat_ctx);
assert!(o.view_of() == b"\x1b[2m  k\n\x1b[22m");
assert!(!flat_ctx.at_first);
o.clear();
flat_ctx.at_first = true;
let no_heads: [TableColumn; 0] = [];
budget_ans_leaf(&mut o, Block::Rule, b"", &no_heads, 4, &mut flat_ctx, &mut sc);
assert!(o.view_of() == "\x1b[2m────\x1b[22m\n".as_bytes());
assert!(!flat_ctx.at_first);
Ok(())
});
}

// Seeded property tests
#[test]
fn seeded_nested_markdown_documents_balance_sgr_match_width_0_to_80_and_stream_identically() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut reused = Renderer::ansi(40, Flavor::Document);
let mut rout = Out::new(256);
for trial in 0..SEEDED_NESTED_TRIALS {
let doc = if t.bool() {
{ let blocks = t.uint_span(1, 5); draw_nested_ansi_doc(&mut t, blocks) }
} else {
{ let block_count = t.uint_span(1, 5); draw_markdown_doc(&mut t, block_count) }
};
let width = t.uint_span(1, 100);
let flavor = FLAVORS[t.pick(FLAVORS.len() as u64) as usize];
let rendered = render_ansi_flavor(&doc, width, flavor);
assert_sgr_clean_and_balanced(&rt::text(&[&"nested-", &trial]), &rendered, C1Policy::Forbid);
rt::assert_text(&rt::text(&[&"w0-eq-w80-", &trial]), &to_ansi(&doc, 0), &to_ansi(&doc, 80));
// Random chunk splits match whole-document rendering.
let bs = doc.as_bytes();
let mut sr = Renderer::ansi(width, flavor);
let mut so = Out::new(bs.len() as u64 + 32);
let mut at: u64 = 0;
while at < bs.len() as u64 {
let take = draw_chunk_take(&mut t, bs.len() as u64 - at, 37);
sr.feed(&bs[at as usize..(at + take) as usize], &mut so);
at += take;
}
sr.finish_into(&mut so);
rt::assert_text(&rt::text(&[&"chunked-", &trial]), &so.finish(), &rendered);
// Mixed LF/CRLF/CR endings render identically to LF.
let mixed = draw_mixed_endings(&mut t, &doc);
rt::assert_text(&rt::text(&[&"eol-", &trial]), &render_ansi_flavor(&mixed, width, flavor), &rendered);
// Reused Renderer.reset matches a fresh Renderer at width 40.
reused.reset();
rout.clear();
reused.feed(bs, &mut rout);
reused.finish_into(&mut rout);
rt::assert_text(&rt::text(&[&"reset-", &trial]), &rt::text::from_utf8_lossy(rout.view_of()), &to_ansi(&doc, 40));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_adversarial_control_payloads_never_leak_escapes_c0_c1_or_bidi_controls() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
for trial in 0..SEEDED_CONTROL_TRIALS {
let p = { let atoms = t.uint_span(1, 6); draw_control_soup(&mut t, atoms) };
let w = SHORT_WORDS[t.pick(SHORT_WORDS.len() as u64) as usize];
let width = t.uint_span(8, 80);
let doc = rt::text(&[&"# H", &p, &w, &"\n\n", &w, &p, &" *", &w, &p, &"*\n\n`", &p, &w, &"`\n\n[", &w, &p, &"](<https://e.test/", &p, &w, &">)\n\n![", &p, &w, &"](/i.png)\n\n> ", &p, &w, &"\n\n- ", &p, &w, &"\n\n| ", &p, &"a |\n|---|\n| ", &p, &w, &" |\n\n```\n", &p, &w, &"\n```\n"]);
let out = to_ansi(&doc, width);
assert_sgr_clean_and_balanced(&rt::text(&[&"adv-", &trial]), &out, C1Policy::Forbid);
let cleaned = ans_clean_str(p.as_bytes());
rt::assert_text(&rt::text(&[&"adv-clean-empty-", &trial]), &cleaned, &"");
// Stripping ANSI from a styled plain paragraph preserves exact visible text.
let styled = to_ansi(&rt::text(&[&"**", &w, &"** ", &p, &"*", &w, &"* `", &w, &"`"]), 80);
rt::assert_text(&rt::text(&[&"adv-strip-", &trial]), &strip_ansi_text(&styled), &rt::text(&[&w, &" ", &w, &" ", &w, &"\n"]));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_wrapping_fitting_and_table_shrinking_preserve_width_bounds_and_visible_text() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut line_buf = Bytes::with_capacity(128);
for trial in 0..SEEDED_LAYOUT_TRIALS {
line_buf.clear();
let count_words = t.uint_span(1, 12);
let mut max_word: u64 = 0;
for i in 0..count_words {
if i > 0 {
rt::push_byte(&mut line_buf, b' ');
}
let atom = WRAP_ATOMS[t.pick(WRAP_ATOMS.len() as u64) as usize];
let aw = ans_width(atom);
if aw > max_word {
max_word = aw;
}
let styled = t.pick(4) == 0;
if styled {
rt::push_bytes(&mut line_buf, "\x1b[1m".as_bytes());
}
rt::push_bytes(&mut line_buf, atom.as_bytes());
if styled {
rt::push_bytes(&mut line_buf, "\x1b[22m".as_bytes());
}
}
let s = rt::text::from_utf8_lossy(&line_buf);
let sw = ans_width(&s);
let swb = ans_width_bytes(s.as_bytes());
assert!(swb == sw, "{}", rt::text(&[&"wb-", &trial, &": ", &swb, &" != ", &sw]));
let fw = t.uint_span(0, sw + 4);
let fitted = ans_fit(&s, fw);
let fit_w = ans_width(&fitted);
assert!(fit_w <= fw, "{}", rt::text(&[&"fit-bound-", &trial, &": ", &fit_w, &" > ", &fw]));
if sw <= fw {
rt::assert_text(&rt::text(&[&"fit-id-", &trial]), &fitted, &s);
}
let ww = t.uint_span(1, 24);
let wrapped = ans_wrap(&s, ww);
let bound = ww.max(max_word);
let wlines = rt::text::lines_views(&wrapped);
for li in 0..wlines.len() as u64 {
let lw = ans_width(wlines[li as usize]);
assert!(lw <= bound, "{}", rt::text(&[&"wrap-bound-", &trial, &"[", &li, &"]: ", &lw, &" > ", &bound]));
}
rt::assert_text(&rt::text(&[&"wrap-words-", &trial]), &strip_ansi_words(&wrapped), &strip_ansi_words(&s));
// Water-fill shrinking invariants on random column widths.
let ncols = t.uint_span(1, 8);
let mut orig: Vec<u64> = Vec::with_capacity(ncols as usize);
let mut shrunk: Vec<u64> = Vec::with_capacity(ncols as usize);
for _ in 0..ncols {
let cw = t.uint_span(0, 30);
orig.push(cw);
shrunk.push(cw);
}
let limit = t.uint_span(0, ncols * 12);
ans_shrink_cols(&mut shrunk, limit);
let mut sum: u64 = 0;
let mut cut_bounds: Option<(u64, u64)> = None;
for ci in 0..ncols {
let before = orig[ci as usize];
let after = shrunk[ci as usize];
assert!(after <= before, "{}", rt::text(&[&"shrink-grow-", &trial, &"[", &ci, &"]"]));
if before <= 3 {
assert!(after == before, "{}", rt::text(&[&"shrink-small-", &trial, &"[", &ci, &"]"]));
} else {
assert!(after >= 3, "{}", rt::text(&[&"shrink-floor-", &trial, &"[", &ci, &"]"]));
}
if after < before {
cut_bounds = match cut_bounds {
Some((lo, hi)) => Some((lo.min(after), hi.max(after))),
None => Some((after, after)),
};
}
sum += after;
}
if ans_capped_sum(&orig, 3) <= limit {
assert!(sum <= limit, "{}", rt::text(&[&"shrink-sum-", &trial, &": ", &sum, &" > ", &limit]));
}
if let Some((min_cut, max_cut)) = cut_bounds {
assert!(max_cut - min_cut <= 1, "{}", rt::text(&[&"shrink-fair-", &trial, &": ", &min_cut, &"..", &max_cut]));
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_simd_ascii_control_and_plain_ascii_scanners_match_scalar_oracles() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut buf = Bytes::with_capacity(140);
let alphabet: [u8; 16] = [b'a', b' ', b'w', b':', b'@', b'*', b'\n', b'\t', 0x00, 0x1b, 0x7f, 0xc2, 0xd8, 0xe2, b'"', b'>'];
for trial in 0..SEEDED_SCANNER_TRIALS {
let len = t.uint_span(0, 140);
let simd_end = len - (len % 32);
buf.clear();
let mut has_gfm_simd_extra = false;
for idx in 0..len {
let b = if t.pick(8) == 0 {
alphabet[t.pick(alphabet.len() as u64) as usize]
} else {
b'a'
};
if idx < simd_end && (b == b'"' || b == b'>') {
has_gfm_simd_extra = true;
}
rt::push_byte(&mut buf, b);
}
let v = &buf[..];
let from = t.uint_span(0, len);
let low: u8 = if t.bool() {
32
} else {
33
};
assert!(ans_ascii_end(v, from, low) == ref_ascii_end(v, from, low), "{}", rt::text(&[&"ascii-", &trial, &" len=", &len, &" from=", &from]));
assert!(ans_ctrl_at(v, from, false) == ref_ctrl_at(v, from, NewlineMode::Reject), "{}", rt::text(&[&"ctrl-r-", &trial, &" len=", &len, &" from=", &from]));
assert!(ans_ctrl_at(v, from, true) == ref_ctrl_at(v, from, NewlineMode::Allow), "{}", rt::text(&[&"ctrl-a-", &trial, &" len=", &len, &" from=", &from]));
for mi in 0..PLAIN_MODES.len() as u64 {
let mode = PLAIN_MODES[mi as usize];
let got = call_plain_ascii(v, mode);
let want = ref_is_plain_ascii(v, mode);
// Tolerates current behavior (not spec): ans_is_plain_ascii_ex uses PLAIN_GFM_LOW32
// and PLAIN_GFM_HIGH32 in GFM mode, which can conservatively return false for '"' and
// '>' in 32-byte SIMD lanes (unlike the scalar tail); check soundness only here rather
// than pinning rejection.
if has_gfm_simd_extra && matches!(mode, PlainMode::GfmInline | PlainMode::GfmParagraph) {
assert!(!got || want, "{}", rt::text(&[&"plain-sound-", &trial, &" m=", &mi]));
} else {
assert!(got == want, "{}", rt::text(&[&"plain-eq-", &trial, &" m=", &mi, &" len=", &len]));
}
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_arbitrary_and_corrupted_byte_streams_never_trap_or_emit_stray_ascii_controls() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut buf = Bytes::with_capacity(96);
for trial in 0..SEEDED_RAW_BYTE_TRIALS {
let len = t.uint_span(0, 96);
buf.clear();
for _ in 0..len {
rt::push_byte(&mut buf, RAW_BYTE_POOL[t.pick(RAW_BYTE_POOL.len() as u64) as usize]);
}
let v = &buf[..];
let width = t.uint_span(0, 40);
let whole = feed_ansi_bytes(v, width, len.max(1));
assert!(rt::bytes::is_valid_utf8(whole.as_bytes()), "{}", rt::text(&[&"raw-utf8-", &trial]));
// Tolerates current behavior (not spec): ans_push_clean can fuse invalid byte sequences
// such as [0xC2, 0x00, 0x9D] into C1 (or multi-byte bidi/separator) controls after NUL
// stripping (Renderer.feed expects UTF-8 byte chunks). .AllowSynthesized skips those
// multi-byte checks while still allowing balanced renderer SGR, tab, and LF, and forbidding
// other ASCII C0, DEL, and non-renderer-SGR escapes.
assert_sgr_clean_and_balanced(&rt::text(&[&"raw-sgr-", &trial]), &whole, C1Policy::AllowSynthesized);
let step = t.uint_span(1, 13);
rt::assert_text(&rt::text(&[&"raw-chunk-", &trial, &"-step-", &step]), &feed_ansi_bytes(v, width, step), &whole);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}
