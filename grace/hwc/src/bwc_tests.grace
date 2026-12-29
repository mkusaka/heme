// Test numbers refer to the order in apps/bwc/bwc_tests.blood.
use std.str
use count
use count.words
use count.width
use count.max_line
use options

pub fn raw(hex: str) -> Bytes {
    var d = Bytes.new()
    var i = 0
    let digits = "0123456789abcdef"
    while i < str.len(hex) {
        let a = str.find(digits,str.slice(hex,i,i+1))
        let b = str.find(digits,str.slice(hex,i+1,i+2))
        assert(a >= 0 && b >= 0)
        d.push(a*16+b); i += 2
    }
    d
}
pub fn counts_bytes(d: Bytes, w: i64, utf: bool) -> Vec[i64] {
    var c = count.new_counts(utf)
    count.scan(mut c,d,w); count.finish(mut c,w)
    c
}
fn counts_of(s: str) -> Vec[i64] { counts_bytes(Bytes.from_str(s),31,true) }
pub fn expect(c: Vec[i64], l: i64, w: i64, m: i64, b: i64, longest: i64) {
    assert(c[0] == l && c[1] == w && c[2] == m && c[3] == b && c[4] == longest)
}
pub fn same(a: Vec[i64], b: Vec[i64]) {
    for i in 0..5 { assert(a[i] == b[i]) }
}
pub fn ref_counts(d: Bytes, w: i64, utf: bool) -> Vec[i64] {
    var c = count.new_counts(utf)
    c[3] = d.len()
    for i in 0..d.len() { count.step(mut c,d[i],w) }
    count.finish(mut c,w)
    c
}
pub fn compare(d: Bytes, w: i64, utf: bool) {
    same(counts_bytes(d,w,utf),ref_counts(d,w,utf))
}
pub fn chunked(d: Bytes, size: i64, w: i64) -> Vec[i64] {
    var c = count.new_counts(true)
    var chunk = Bytes.new()
    for i in 0..d.len() {
        chunk.push(d[i])
        if chunk.len() == size { count.scan(mut c,chunk,w); chunk.clear() }
    }
    count.scan(mut c,chunk,w); count.finish(mut c,w)
    c
}
pub fn splits(d: Bytes, w: i64) {
    let one = ref_counts(d,w,true)
    for i in 1..(d.len()+2) { same(one,chunked(d,i,w)) }
}
pub fn alignments(d: Bytes,w: i64) {
    for i in 0..64 {
        var buf = Bytes.zeroed(128+d.len())
        buf.copy_from(i,d,0,d.len())
        compare(buf,w,true)
    }
}
test "1 empty" { expect(counts_of(""),0,0,0,0,0) }
test "2 no final newline" { expect(counts_of("abc"),0,1,3,3,3) }
test "3 CRLF" { expect(counts_of("a\r\nb\r\n"),2,2,6,6,1) }
test "4 tabs VT FF" {
    expect(counts_of("a\tb\n"),1,2,4,4,9)
    expect(counts_bytes(raw("610b620c630a"),31,true),1,3,6,6,2)
}
test "5 scalar counts and width" {
    expect(counts_of("é\n"),1,1,2,3,1)
    expect(counts_of("日本語\n"),1,1,4,10,6)
}
test "6 chunk boundaries" { splits(Bytes.from_str("ab é\nworld\n"),31) }
test "7 split words" { expect(chunked(Bytes.from_str("hello world"),3,31),0,2,11,11,11) }
test "8 line-only vs full" { compare(Bytes.from_str("one\ntwo\nthree\n"),9,true) }
test "9 multi-file addition" {
    var c = counts_of("a b\n")
    count.add(mut c,counts_of("cccc\n")); expect(c,2,3,9,9,4)
}
test "10 punctuation and invisible marks" {
    expect(counts_of("—\n–\n’\n"),3,3,6,12,1)
    expect(counts_bytes(raw("61e2808b62efbbbf630a"),31,true),1,1,6,10,3)
}
test "11 truncated lead before newline" {
    expect(counts_bytes(raw("c30a090a"),31,true),2,1,3,4,8)
    expect(counts_bytes(raw("c30ae280940a"),31,true),2,2,3,6,1)
}
pub fn field(hex: str, utf: bool, i: i64) -> i64 {
    let c = counts_bytes(raw(hex),31,utf)
    c[i]
}
test "12 invalid UTF8 and emoji" {
    let bad = str.split("c3 c3ff c0af 8080 eda080 f09f98"," ")
    for i in 0..bad.len() { assert(field(bad.get(i),true,2) == 0) }
    assert(field("c361",true,2) == 1 && field("e228a1",true,2) == 1)
    assert(field("61ff620a",true,2) == 3)
    expect(counts_bytes(raw("f09f9880"),31,true),0,1,1,4,2)
}
test "13 invalid split independence" { splits(raw("c30ae228a10af09f9880"),31) }
test "14 Unicode spaces and invalid words" {
    let spaces = str.split("61c2a0620a 61e38080620a 61e28083620a"," ")
    for i in 0..spaces.len() { assert(field(spaces.get(i),true,1) == 2); splits(raw(spaces.get(i)),31) }
    let joined = str.split("61ff62 ff 61c362 00 6101627f"," ")
    for i in 0..joined.len() { assert(field(joined.get(i),true,1) == 1) }
}
test "15 Arabic forms and CJK combining marks" {
    for i in 0xfec0..0xfefd { assert(width.char_width(i,true) == 1) }
    for i in 0xfdf0..0xfe00 { assert(width.char_width(i,true) == 1) }
    for i in 0x302a..0x302e { assert(width.char_width(i,true) == 0) }
    for i in 0xfe10..0xfe1a { assert(width.char_width(i,true) == 2) }
    assert(width.char_width(0xff60,true) == 2 && width.char_width(0xff61,true) == 1)
    expect(counts_of("が\n"),1,1,3,7,2)
}
test "16 combining and emoji" {
    expect(counts_of("कु\n"),1,1,3,7,1)
    expect(counts_of("אְ\n"),1,1,3,5,1)
    expect(counts_of("بً\n"),1,1,3,5,1)
    expect(counts_of("✨⚡🪄\n"),1,1,4,11,6)
    expect(counts_bytes(Bytes.from_str("✨\n"),31,false),1,1,4,4,0)
}
test "17 glibc exceptions and flags" {
    for i in 0x3248..0x3250 { assert(width.char_width(i,true) == 2) }
    assert(width.char_width(0x1171e,true) == 0)
    assert(width.char_width(0x2630,true) == 1 && width.char_width(0x268f,true) == 1)
    assert(width.char_width(0x1d300,true) == 1 && width.char_width(0x1d376,true) == 1)
    expect(counts_of("🇺🇸\n"),1,1,3,9,2)
}
test "18 word joiner" {
    expect(counts_bytes(raw("61e281a0620a"),31,true),1,2,4,6,2)
    assert(words.is_word_space(160) && words.is_word_space(8199) && words.is_word_space(8239) && !words.is_word_space(8203))
}
test "19 single byte counts and C spaces" {
    expect(counts_of("café\n"),1,1,5,6,4)
    expect(counts_bytes(Bytes.from_str("café\n"),31,false),1,1,6,6,3)
    assert(field("6109620a",false,4) == 9)
    for i in 9..14 { var d = raw("610062"); d[1] = i; expect(counts_bytes(d,2,false),0,2,0,3,0) }
}
test "20 single byte words except whitespace" {
    let one = str.split("c3a90a ff 61ff62 80 c285 610162 01 00 7f20"," ")
    for i in 0..one.len() { assert(field(one.get(i),false,1) == 1) }
    let two = str.split("ff20ff 610b62 61a062 e8a18020e6b6b20a"," ")
    for i in 0..two.len() { assert(field(two.get(i),false,1) == 2) }
    assert(field("a0",false,1) == 0)
}
test "21 single byte vector high runs" {
    var d = Bytes.new()
    for i in 0..64 { d.push(255) }
    d[20] = 32; d[41] = 32; d[42] = 120
    expect(counts_bytes(d,18,false),0,3,0,64,3); compare(d,2,false)
}
test "22 only explicit UTF8 codesets" {
    assert(count.locale_encoding("C.UTF-8") && count.locale_encoding("C.utf8"))
    assert(count.locale_encoding("en_US.UTF-8") && count.locale_encoding("en_US.utf-8@euro"))
    let c = str.split("C POSIX en_US.ISO-8859-1 en_US de_DE not_a_real_locale UTF-8"," ")
    for i in 0..c.len() { assert(!count.locale_encoding(c.get(i))) }
    assert(!count.locale_encoding(""))
}
test "23 stat-sized only when no scan" {
    assert(count.stat_sized(8,true) && count.stat_sized(8,false))
    assert(count.stat_sized(4,false) && !count.stat_sized(4,true))
    assert(count.stat_sized(12,false) && !count.stat_sized(12,true))
    assert(!count.stat_sized(9,false) && !count.stat_sized(31,true))
}
fn parse(s: str) -> i64 {
    var paths = StrVec.new()
    var stdin: Vec[i64] = Vec.new()
    options.parse_raw_words(str.split(s," "),mut paths,mut stdin)
}
test "30 clustered and long flags" {
    assert(parse("--lines --words --bytes --chars --max-line-length") == 31)
    assert(parse("-lwc -- -file") == 11 && parse("") == 11)
    assert(parse("-h") == 32 && parse("--version") == 64)
    assert(parse("--bogus") == -1 && parse("--lines=true") == -1)
}
test "31 stdin vs literal dash" {
    assert(parse("-V") == 64 && parse("--help") == 32)
    var paths = StrVec.new()
    var stdin: Vec[i64] = Vec.new()
    assert(options.parse_raw_words(str.split("-l - a.txt -- - -b"," "),mut paths,mut stdin) == 1)
    assert(paths.join(" ") == "- a.txt - -b")
    assert(stdin[0] == 1 && stdin[1] == 0 && stdin[2] == 0 && stdin[3] == 0)
}
test "32 completion shells" {
    let names = str.split("bash fish zsh"," ")
    for i in 0..3 {
        let s = names.get(i)
        assert(parse("--completions "+s) == 128+i && parse("--completions="+s) == 128+i)
        assert(parse("-l --completions "+s) == 128+i)
        assert(str.contains(options.complete(128+i),"hwc"))
    }
    assert(parse("--completions") == -1 && parse("--completions=bogus") == -1)
    assert(parse("--completions -") == -1 && parse("--completions --") == -1)
    assert(parse("--completions "+raw("ff").to_str()) == -1 && parse("-- --completions bash") == 11)
}
