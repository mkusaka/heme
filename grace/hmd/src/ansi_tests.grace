use std.str
use render_ansi
fn main() -> i64 { 0 }
fn assert_strip(s: str, want: str) { assert(render_ansi.strip_into(s) == want) }

// pkg/ansi/scan_tests.blood: valid UTF-8 cases for the KeepPairs path.
// Stream normalization represents an embedded zero by FF.
test "KeepPairs preserves incomplete intermediate link closers without retaining ESC" {
    assert_strip("[x](u\x1b)","[x](u)")
    assert_strip("[x](u\x1b)\x1b[0mXYZ","[x](u)XYZ")
    assert_strip("[x](u\x1b)☃","[x](u)☃")
    assert_strip("[x](u\x1b)\xff","[x](u)")
    assert_strip("[x](u\x1b)\x7f","[x](u)")
    assert_strip("[x](u\x1b)\xff\x18","[x](u)")
    assert_strip("[x](u\x1b)\n","[x](u)\n")
    assert_strip("[x](u\x1b) ","[x](u) ")
    assert_strip("[x](u\x1b))","[x](u))")
    assert_strip("[x](u\x1b )","[x](u)")
    assert_strip("[x](u\x1b()","[x](u)")
    assert_strip("[x](u \"t\x1b\")","[x](u \"t\")")
    assert_strip("[x](u 't\x1b')","[x](u 't')")
    assert_strip("[x](u (t\x1b))","[x](u (t))")
    assert_strip("[x](u\x1b\x1b)","[x](u)")
    assert_strip("a\x1b)\x1b7","a)\x1b7")
    assert_strip("b\x1b(\x1b[0mXYZ","bXYZ")
    assert_strip("b\x1b(","b")
    assert_strip("a\x1b(Bb","ab")
    assert_strip("a\x1b)0b","ab")
    assert_strip("a\x1b)~b","ab")
    assert_strip("a\x1b\"pb","ab")
    assert_strip("[x](u\x1b) more","[x](uore")
    assert_strip("[x](<\x07\x1b>)","[x](<\x07\x1b>)")
}
test "control strings abort on CAN, SUB, stray ESC, and non-ST C1 controls" {
    assert_strip("\x1b]0;t\x1b[1mVIS\x07","VIS\x07")
    assert_strip("\x1b]0;t\x1b[31mred\x1b[0m","red")
    assert_strip("a\x1b]0;t\x18b","ab")
    assert_strip("a\x1bPdcs\x1ab","ab")
    assert_strip("a\x1b_apc\x18b","ab")
    assert_strip("a\x1b]0\xc2\x9b31mb","ab")
}
test "CSI ignores embedded NUL" { assert_strip("A\x1b[3\xff1mB","AB") }
test "CSI and intermediate retain executed C0, ignore DEL and abort on CAN or SUB" {
    assert_strip("A\x1b[3\x7f1mX","AX")
    assert_strip("A\x1b[31\x08mB","A\x08B")
    assert_strip("A\x1b(\rBX","A\rX")
    assert_strip("a\x1b[1\tmb","a\tb")
    assert_strip("a\x1b[31\x18mb","amb")
    assert_strip("a\x1b[31\x1amb","amb")
    assert_strip("a\x1b(\x18Bb","aBb")
    assert_strip("[x](u\x1b)\x18","[x](u)")
    assert_strip("[x](u\x1b)\x1a","[x](u)")
    assert_strip("[x](u\x1b\"\x18","[x](u\"")
    assert_strip("[x](u\x1b \t)\x18","[x](u\t)")
    assert_strip("a\x1b[31\x1b[0mb","ab")
    assert_strip("a\x1b\x7f]0;t\x07X","aX")
    assert_strip("a\x1b]0;t\rb\x07X","aX")
    assert_strip("a\x1b\rPbody\x1b\\X","a\rX")
}
