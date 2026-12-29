use std.str
use bmd
use bmd.{Args}
use stream
use argv

fn main() -> i64 { 0 }
fn parse(words: str, mut a: Args) -> i64 {
    let args = str.split(words," ")
    bmd.parse_raw_words(args,a)
}
fn empty_args() -> Args { Args { flavor: 0, web: false, trust: false, width: 0, file: 0 } }

test "bmd defaults to ANSI at width 80 reading stdin" {
    var a = empty_args()
    assert(parse("hmd",a) == 1)
    assert(!a.web && a.flavor == 0 && a.width == 80 && !a.trust && a.file == 0)
}
test "the last output and dialect flags win independently" {
    var a = empty_args()
    assert(parse("hmd --ansi --html --width 60 --unsafe-html doc.md",a) == 1)
    assert(a.web && a.trust && a.width == 60 && a.file == 6)
    assert(parse("hmd --html --commonmark --ansi --gfm",a) == 1)
    assert(!a.web && a.flavor == 2)
    assert(parse("hmd --gfm --commonmark",a) == 1)
    assert(a.web && a.flavor == 1 && !a.trust)
}
test "a bare dash reads stdin and double dash makes every file literal" {
    var a = empty_args()
    assert(parse("hmd -",a) == 1 && a.file == 0)
    assert(parse("hmd -- -",a) == 1 && a.file == 2)
    assert(parse("hmd -- --html",a) == 1 && a.file == 2 && !a.web)
    assert(parse("hmd - other.md",a) == 2)
    assert(parse("hmd other.md -",a) == 2)
    assert(parse("hmd --bogus",a) == 2)
}
test "every width must be a positive decimal and the last wins" {
    var a = empty_args()
    assert(parse("hmd --width 10 --width=20",a) == 1 && a.width == 20)
    assert(parse("hmd --width=20 --width 010",a) == 1 && a.width == 10)
    assert(parse("hmd --width 18446744073709551615",a) == 1 && a.width > 0)
    let bad = str.split("--width 0|--width 0 --width=20|--width 20 --width=0|--width -|--width nope|--width=|--width=12px|--width=+10|--width=18446744073709551616|--width|--width=20 --width","|")
    for i in 0..bad.len() { assert(parse("hmd "+bad.get(i),a) == 2) }
}
test "help, version and completions print their own pages before width validation" {
    var a = empty_args()
    assert(parse("hmd --width nope --help",a) == 0)
    assert(parse("hmd --width 0 --version",a) == 0)
    assert(parse("hmd --completions fish --width 0",a) == 0)
    assert(parse("hmd --version --width",a) == 2)
}
test "parse_raw_words keeps non-UTF-8 paths and diagnoses non-UTF-8 widths" {
    var a = empty_args()
    assert(parse("hmd --width \xff --width=20",a) == 2)
    assert(parse("hmd --width=12\xff",a) == 2)
    assert(parse("hmd --width 120 x\xff",a) == 1 && a.width == 120 && a.file == 3)
    assert(parse("hmd -- -\xff",a) == 1 && a.file == 2)
    assert(argv.display_safe("x\xff") == "x\\xff")
}
fn check_end(s: str, expected: i64) {
    let b = Bytes.from_str(s)
    assert(stream.chunk_end(b,b.len(),false) == expected)
    assert(stream.chunk_end(b,b.len(),true) == b.len())
}
test "chunk_end holds only proper scalar prefixes" {
    check_end("",0); check_end("ab",2); check_end("é",2); check_end("✓",3); check_end("🌿",4)
    check_end("a\xc3",1); check_end("\xe2\x9c",0); check_end("x\xf0",1)
    check_end("x\xf0\x9f",1); check_end("x\xf0\x9f\x8c",1)
    check_end("\x80",1); check_end("\xc0",1); check_end("\xc1",1)
    check_end("\xf5",1); check_end("\xff",1); check_end("\xe0\x9f",2)
    check_end("\xed\xa0",2); check_end("\xf4\x90",2)
}
test "stdout receives complete blocks before a later malformed stdin chunk" {
    var b = Bytes.from_str("# Ready\n\n"+str.repeat("\n",65527))
    b.push(255)
    var ok = true
    let result = stream.render(b,0,true,false,80,mut ok)
    assert(!ok && result.to_str() == "<h1 id=\"ready\">Ready</h1>\n")
}
test "CommonMark escapes raw HTML and leaves GFM strikethrough literal" {
    let b = Bytes.from_str("# One\n\n~~Hi~~\n\n<script>alert(1)</script>\n")
    var ok = true
    let result = stream.render(b,1,true,false,80,mut ok)
    assert(ok && result.to_str() == "<h1>One</h1>\n<p>~~Hi~~</p>\n<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n")
}
