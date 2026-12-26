//! Tables of `diff_tests.blood`. Positions in refusals are left out: hdiff does not report them.
use crate::compare::Space;
use crate::patch::Refusal;
type Refused = (&'static str, &'static str, Refusal);

pub const TRICKY_LINES: [&str; 8] = [
    "-- dashed",
    "++ plussed",
    "--- header lookalike",
    "+++ plus lookalike",
    "@@ -1 +1 @@",
    "\\ No newline at end of file",
    "diff --git a/x b/x",
    "",
];

pub const EDGE_SAMPLES: [&str; 13] = [
    "", "\n", "\n\n", "a", "a\n", "b", "b\n", "a\r\n", "a\r", "a\nb", "A\nb", "a\nb\n", "A\nb\n",
];

pub const WS_ALPHA: [u8; 16] = [
    b'a', b'z', b'A', b'Z', b'@', b'[', b'`', b'{', b' ', b'\t', b'\r', b'\n', 11, 12, 0xc1, 0xe1,
];

pub const WS_SEAMS: [usize; 13] = [0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 96, 128];

pub const UNIFIED_VECTORS: [(&str, &str, &str, usize, &str); 12] = [
    (
        "one change",
        "a\nb\nc\n",
        "a\nB\nc\n",
        3,
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
    ),
    ("identical", "same\n", "same\n", 3, ""),
    ("both empty", "", "", 3, ""),
    (
        "insert top",
        "a\n",
        "x\na\n",
        3,
        "--- A\n+++ B\n@@ -1 +1,2 @@\n+x\n a\n",
    ),
    (
        "insert empty",
        "",
        "x\n",
        0,
        "--- A\n+++ B\n@@ -0,0 +1 @@\n+x\n",
    ),
    (
        "single line",
        "a\n",
        "b\n",
        0,
        "--- A\n+++ B\n@@ -1 +1 @@\n-a\n+b\n",
    ),
    (
        "zero ctx",
        "a\nb\nc\n",
        "a\nB\nc\n",
        0,
        "--- A\n+++ B\n@@ -2 +2 @@\n-b\n+B\n",
    ),
    (
        "join ctx 3",
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n",
        "1\nX\n3\n4\n5\n6\n7\nY\n9\n",
        3,
        "--- A\n+++ B\n@@ -1,9 +1,9 @@\n 1\n-2\n+X\n 3\n 4\n 5\n 6\n 7\n-8\n+Y\n 9\n",
    ),
    (
        "split ctx 1",
        "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n",
        "1\nX\n3\n4\n5\n6\n7\n8\n9\n10\n11\nY\n",
        1,
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n 1\n-2\n+X\n 3\n@@ -11,2 +11,2 @@\n 11\n-12\n+Y\n",
    ),
    (
        "no nl both",
        "a\nb",
        "a\nB",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+B\n\\ No newline at end of file\n",
    ),
    (
        "no nl left",
        "a\nb",
        "a\nb\n",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+b\n",
    ),
    (
        "no nl right",
        "a\nb\n",
        "a\nb",
        3,
        "--- A\n+++ B\n@@ -1,2 +1,2 @@\n a\n-b\n+b\n\\ No newline at end of file\n",
    ),
];

pub const BAD_HUNK_HEADERS: [&str; 23] = [
    "@@ -0 +1 @@\n",
    "@@ -1 +0 @@\n",
    "@@ -0,1 +1,1 @@\n",
    "@@ -1,1 +0,1 @@\n",
    "@@-1 +1 @@\n",
    "@@\t-1 +1 @@\n",
    "@@ -1+1 @@\n",
    "@@ -1 +1@@\n",
    "@@ -1 +1 @@@\n",
    "@@ -1 +1 @@junk\n",
    "@@ -1 +1\n",
    "@@ -1 +1 @\n",
    "@@ -1 +1 junk\n",
    "@@ - +1 @@\n",
    "@@ -1, +1 @@\n",
    "@@ -1 +1, @@\n",
    "@@ -x +1 @@\n",
    "@@ -1234567890123456789 +1 @@\n",
    "@@ -1000000000000000000 +1 @@\n",
    "@@ -18446744073709551616 +1 @@\n",
    "@@ -1,1000000000000000000 +1 @@\n",
    "@@ -1 +18446744073709551616 @@\n",
    "@@ -1 +1,1000000000000000000 @@\n",
];

pub const PATCH_ERR_VECTORS: [Refused; 48] = [
    ("", "", Refusal::Bad),
    ("a\n", "not a patch\n", Refusal::Bad),
    ("a\n", "--- a\n--- b\n", Refusal::MultiFile),
    (
        "a\n",
        "diff --git a/1 b/1\ndiff --git a/2 b/2\n",
        Refusal::MultiFile,
    ),
    (
        "a\n",
        "--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        Refusal::MultiFile,
    ),
    (
        "a\n",
        "diff --git a/1 b/1\n--- a/1\n+++ b/1\n@@ -1 +1 @@\n-a\n+A\ndiff --git a/2 b/2\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        Refusal::MultiFile,
    ),
    (
        "-- foo\n",
        "--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- foo\n+++ bar\n--- a/2\n+++ b/2\n@@ -1 +1 @@\n-x\n+X\n",
        Refusal::MultiFile,
    ),
    (
        "a\nb\n",
        "@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -2 +2 @@\n-b\n+B\n",
        Refusal::MultiFile,
    ),
    (
        "a\n",
        "@@ -1 +1 @@\n-a\n+A\n---\tb\n+++\tc\n",
        Refusal::MultiFile,
    ),
    (
        "a\n",
        "---\ta/1\n+++\tb/1\n@@ -1 +1 @@\n-a\n+A\n---\ta/2\n+++\tb/2\n@@ -1 +1 @@\n-x\n+X\n",
        Refusal::MultiFile,
    ),
    (
        "a\n",
        "@@ -1 +1 @@\n-a\n+A\ndiff --git a/2 b/2\n",
        Refusal::MultiFile,
    ),
    (
        "a\nb\n",
        "diff --git a/1 b/1\n@@ -1 +1 @@\n-a\n+A\n--- a/2\n+++ b/2\n@@ -2 +2 @@\n-b\n+B\n",
        Refusal::MultiFile,
    ),
    ("a\n", "--- a\n+++ b\n@@ -1 +1\n-a\n+b\n", Refusal::Bad),
    ("a\n", "--- a\n+++ b\n@@ -1 +0 @@\n-a\n+b\n", Refusal::Bad),
    (
        "a\nb\nc\n",
        "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -2 +2 @@\n-b\n+B\n",
        Refusal::Bad,
    ),
    (
        "a\nb\nc\n",
        "@@ -2 +2 @@\n-b\n+B\n@@ -1 +1 @@\n-a\n+A\n",
        Refusal::Bad,
    ),
    ("a\nb\n", "@@ -1,2 +1,2 @@\n-a\n+A\n", Refusal::Bad),
    ("a\nb\n", "@@ -1 +1 @@\n-a\n+A\n b\n", Refusal::Bad),
    ("a\nb\n", "@@ -1 +1 @@\n-a\n+A\n-b\n", Refusal::Bad),
    ("a\n", "@@ -1 +1 @@\n-a\n+A\n+x\n", Refusal::Bad),
    ("a\n", "@@ -1 +1 @@\n\\ stray\n-a\n+A\n", Refusal::Bad),
    (
        "a",
        "@@ -1 +1 @@\n-a\n\\ No newline at end of file\n\\ stray\n+A\n",
        Refusal::Bad,
    ),
    ("a\n", "@@ -1 +1 @@\n-a\n\\nospace\n+A\n", Refusal::Bad),
    ("a\n", "@@ -1 +1 @@\n-a\n+b", Refusal::Bad),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n+X",
        Refusal::Bad,
    ),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b",
        Refusal::Bad,
    ),
    (
        "a\nb\nc\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-a\n+X\n b",
        Refusal::Bad,
    ),
    ("a\n", "--- a\n+++ b\n@@ -1 +1 @@\n-a\n+", Refusal::Bad),
    (
        "a\n\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-a\n+X\n ",
        Refusal::Bad,
    ),
    (
        "a\nb",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+X",
        Refusal::Bad,
    ),
    (
        "\n",
        "@@ -1 +1 @@\n\n\\ No newline at end of file\n",
        Refusal::Bad,
    ),
    (
        "a",
        "@@ -1,1 +1,2 @@\n+x\n\\ No newline at end of file\n+y\n",
        Refusal::Bad,
    ),
    (
        "a\nb\n",
        "@@ -1,1 +1,1 @@\n-a\n+A\n\\ No newline at end of file\n",
        Refusal::Bad,
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,1 +1,1 @@\n-one\n+ONE\n\\ No newline at end of file\n",
        Refusal::Bad,
    ),
    ("a", "@@ -1,0 +2 @@\n+b\n", Refusal::Bad),
    (
        "first\nsecond",
        "--- a\n+++ b\n@@ -2,0 +3 @@\n+third\n",
        Refusal::Bad,
    ),
    (
        "a\nb\nc\n",
        "@@ -1 +1 @@\n-a\n+A\n\\ No newline at end of file\n@@ -3 +3 @@\n-c\n+C\n",
        Refusal::Bad,
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-one\n+ONE\n\\ No newline at end of file\n two\n",
        Refusal::Bad,
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n-one\n+ONE\n\\ No newline at end of file\n+TWO\n",
        Refusal::Bad,
    ),
    (
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1 +1 @@\n-one\n+ONE\n\\ No newline at end of file\n@@ -2 +2 @@\n-two\n+TWO\n",
        Refusal::Bad,
    ),
    (
        "one",
        "--- a\n+++ b\n@@ -1,1 +1,2 @@\n one\n\\ No newline at end of file\n+two\n",
        Refusal::Bad,
    ),
    ("a\n", "@@ -5 +5 @@\n-x\n+y\n", Refusal::Mismatch),
    (
        "a\n",
        "@@ -999999999999999999 +1 @@\n-a\n+b\n",
        Refusal::Mismatch,
    ),
    (
        "a\nb\n",
        "--- A\n+++ B\n@@ -100 +100 @@\n-x\n+y\n",
        Refusal::Mismatch,
    ),
    ("a\nb\n", "@@ -1,2 +1,2 @@\n a\n-Z\n+B\n", Refusal::Mismatch),
    ("a\n", "@@ -1,2 +1,2 @@\n a\n-b\n+B\n", Refusal::Mismatch),
    (
        "a\nZ\nc\n",
        "--- A\n+++ B\n@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
        Refusal::Mismatch,
    ),
    (
        "a\nb\n",
        "--- A\n+++ B\n@@ -1,4 +1,4 @@\n a\n b\n c\n-d\n+D\n",
        Refusal::Mismatch,
    ),
];

pub const VALID_PATCH_VECTORS: [(&str, &str, &str, &str); 10] = [
    ("heading", "a\n", "@@ -1 +1 @@ fn demo()\n-a\n+b\n", "b\n"),
    ("crlf hdr", "a\n", "@@ -1 +1 @@\r\n-a\n+b\n", "b\n"),
    ("tab hdr", "a\n", "@@ -1 +1 @@\tfn demo()\n-a\n+b\n", "b\n"),
    (
        "hdrless",
        "a\nb\nc\n",
        "@@ -1 +1 @@\n-a\n+A\n@@ -3 +3 @@\n-c\n+C\n",
        "A\nb\nC\n",
    ),
    (
        "dashed",
        "-- foo\n",
        "--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- foo\n+++ bar\n",
        "++ bar\n",
    ),
    (
        "marker eof",
        "a\nb",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n a\n-b\n\\ No newline at end of file\n+X\n\\ No newline at end of file",
        "a\nX",
    ),
    (
        "eof ok",
        "one\ntwo\n",
        "--- a\n+++ b\n@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n\\ No newline at end of file\n",
        "one\nTWO",
    ),
    (
        "del nonl",
        "one",
        "--- a\n+++ b\n@@ -1,1 +1,2 @@\n-one\n\\ No newline at end of file\n+one\n+two\n",
        "one\ntwo\n",
    ),
    (
        "append ok",
        "a\n",
        "--- a\n+++ b\n@@ -1,0 +2 @@\n+b\n",
        "a\nb\n",
    ),
    (
        "blank gap",
        "head\n\ngap_line_kept\n0123456789012345678901234567890123456789\ntail",
        "@@ -1,2 +1,2 @@\n-head\n+HEAD\n\n@@ -4,2 +4,2 @@\n-0123456789012345678901234567890123456789\n+abcdefghijklmnopqrstuvwxyzabcdefghijklmn\n-tail\n\\ No newline at end of file\n+TAIL\n\\ No newline at end of file\n",
        "HEAD\n\ngap_line_kept\nabcdefghijklmnopqrstuvwxyzabcdefghijklmn\nTAIL",
    ),
];

pub const SAME_LINES_VECTORS: [(&str, &str, Space, bool, bool); 16] = [
    ("foo \nbar", "foo\nbar", Space::Change, false, true),
    ("foo \n", "foo", Space::Trailing, false, true),
    ("foo\n\n", "foo\n", Space::Trailing, false, false),
    ("a", "a ", Space::Trailing, false, true),
    ("a\n", "a\n ", Space::All, false, false),
    (" a\n", "a\n", Space::Change, false, false),
    (" a  b\t\n", "ab\n", Space::All, false, true),
    ("a\r\n", "a", Space::Trailing, false, true),
    ("a\nb\n", "a\nc\n", Space::Trailing, false, false),
    (" ", "\t", Space::Trailing, false, true),
    ("a \n", "a\t\n", Space::Trailing, false, true),
    ("a\r\n", "a \n", Space::Trailing, false, true),
    ("a ", "a\t", Space::Trailing, false, true),
    ("a  b\n", "a\t b\n", Space::Trailing, false, false),
    ("AbC_XyZ\n", "abc_xyz\n", Space::Exact, false, false),
    ("AbC_XyZ\n", "abc_xyz\n", Space::Exact, true, true),
];
