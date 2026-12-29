// SIMD and scalar agreement tests adapted from apps/bwc/bwc_tests.blood.
use std.str
use count
use count.width
use count.words
use count.max_line
use bwc_tests.{raw,expect,counts_bytes,field,ref_counts,same,compare,chunked,splits,alignments}

fn ascii() -> Bytes {
    var d = Bytes.new()
    for i in 0..128 { d.push(i) }
    for i in 0..128 { d.push(127-i) }
    d.push(9); d.push(65); d.push(11); d.push(66); d.push(12); d.push(67); d.push(13); d.push(10)
    d
}
test "33 ASCII all values" {
    let d = ascii()
    for w in 1..32 { compare(d,w,true); compare(d,w,false) }
}
test "35 SIMD all alignments" {
    let d = Bytes.from_str(str.repeat("hi café 日本語 🐈\tX\n",12))
    alignments(d,31); alignments(d,11); alignments(d,5)
}
test "36 lead before ASCII block" {
    var d = Bytes.from_str(str.repeat("a",63))
    d.push(226); d.push_str(str.repeat("a",64)); d.push(128); d.push(128); d.push(10)
    expect(counts_bytes(d,31,true),1,1,128,131,127); splits(d,31)
}
test "37 tab-indented lines" {
    var d = Bytes.new()
    for pad in 0..17 { d.push_str(str.repeat("x",pad)); d.push_str("\ty\n") }
    for i in 0..600 {
        d.push_str("ab\tc\td")
        if i%7 == 0 { d.push(10) } else { d.push(101) }
    }
    d.push(10)
    compare(d,16,false); compare(d,19,false); compare(d,16,true); compare(d,19,true)
    for i in 61..66 { same(chunked(d,i,19),ref_counts(d,19,true)) }
}
test "38 u64 saturation" {
    var a = count.new_counts(true)
    var b = count.new_counts(true)
    for i in 0..4 { a[i] = -3; b[i] = 10 }
    a[4] = 5; b[4] = 9
    count.add(mut a,b); expect(a,-1,-1,-1,-1,9)
    assert(width.sat_add(9223372036854775807,1) == (1 << 63))
    let d = Bytes.from_str(str.repeat("a ",80)+"\n")
    a[0] = -1; a[1] = -3; a[2] = -3; a[3] = -3
    count.scan(mut a,d,15); expect(a,-1,-1,-1,-1,9)
    a[6] = -3; count.scan(mut a,Bytes.from_str("\tabc\n"),16)
    assert(a[4] == -1 && a[6] == 0)
}
test "39 NEL vs line and paragraph separator" {
    expect(counts_bytes(raw("61c285620a"),31,true),1,1,4,5,2)
    expect(counts_bytes(raw("61e280a8620a"),31,true),1,2,4,6,2)
    expect(counts_bytes(raw("61e280a9620a"),31,true),1,2,4,6,2)
}
fn multibyte(mut d: Bytes, x: i64) {
    if x < 2048 { d.push(192 | (x >> 6)) }
    else {
        if x < 65536 { d.push(224 | (x >> 12)) }
        else { d.push(240 | (x >> 18)); d.push(128 | ((x >> 12) & 63)) }
        d.push(128 | ((x >> 6) & 63))
    }
    d.push(128 | (x & 63))
}
test "42 UTF8 lead and kana ranges" {
    var d = Bytes.new()
    for x in 128..0x3100 { multibyte(mut d,x); d.push(97) }
    compare(d,31,true); compare(d,2,true)
}
test "43 max line SIMD both locales" {
    let d = Bytes.from_str(str.repeat("\t韓字\ré\nabc\t😀",129))
    for w in 16..32 { compare(d,w,true); compare(d,w,false) }
}
test "46 chars at every split" {
    let d = Bytes.from_str(str.repeat("xé日😀\n",15))
    splits(d,4); splits(d,5); splits(d,13)
}
test "48 overlong truncated surrogate heads" {
    let cases = str.split("c080 e08080 eda080 f0808080 f4908080 f09f e0"," ")
    for i in 0..cases.len() {
        assert(field(cases.get(i),true,2) == 0)
        alignments(raw(cases.get(i)),5)
    }
}
test "49 C locale high words" {
    expect(counts_bytes(Bytes.from_str("é\n"),31,false),1,1,3,3,0)
    expect(counts_bytes(Bytes.from_str(str.repeat("é 血\n",40)),31,false),40,80,280,280,1)
}
test "50 non-space scalars and errors" {
    let joined = str.split("ff 61ff62 80 e280 61e2 01 7f 610162 c285 61c28562 61e2808b620a"," ")
    for i in 0..joined.len() { assert(field(joined.get(i),true,1) == 1) }
    let spaced = str.split("c2a0 e19a80 e28080 e28087 e2808a e280af e2819f e281a0 e38080"," ")
    for i in 0..spaced.len() { assert(field("61"+spaced.get(i)+"62",true,1) == 2) }
}
test "51 word edges" {
    let cases = str.split("ff 61ff62 80 e280 61e2 01 610162 61c28562 61e280a8620a 61e280a862c285630a 61c2a062 e280a8c285"," ")
    for i in 0..cases.len() { let d = raw(cases.get(i)); splits(d,2); splits(d,18) }
}
test "54 encoding default by OS" {
    assert(count.encoding_for_os(2,"") && !count.encoding_for_os(1,""))
    assert(!count.encoding_for_os(2,"C") && !count.encoding_for_os(2,"POSIX"))
    assert(count.encoding_for_os(1,"en_US.utf8"))
}
test "55 lines-only dispatch" {
    for w in 1..32 { assert(count.lines_only(w) == (w == 1 || w == 9)) }
    compare(Bytes.from_str(str.repeat("x\n",20000)),9,true)
}
test "57 inline width and space shortcuts" {
    var d = Bytes.new()
    for x in 0x2000..0x2100 { d.push(97); multibyte(mut d,x) }
    compare(d,31,true); compare(d,2,true)
}
fn span(n: i64) {
    for k in 0..8 {
        var d = Bytes.from_str(str.repeat("a",n-4+k))
        d.push_str("😀日\n"); d.push(255); d.push_str(str.repeat("é",72))
        compare(d,5,true); same(chunked(d,n,4),ref_counts(d,4,true))
    }
}
test "58 4 KiB validator edge" { span(4096) }
test "59 wide spaces and near misses" {
    var d = Bytes.new()
    for x in 0x1fff..0x2062 { multibyte(mut d,x); d.push(120) }
    alignments(d,2)
}
test "60 newline batch boundaries" {
    for n in 125..132 {
        let d = Bytes.from_str(str.repeat("\n",n))
        assert(max_line.count_newlines(d) == n)
    }
    for n in 32637..32644 {
        let d = Bytes.from_str(str.repeat("\n",n))
        assert(max_line.count_newlines(d) == n)
    }
}
test "62 fast width blocks" {
    for i in 128..65536 { assert(width.fast_utf8_width(i) == width.char_width(i,true)) }
}
test "63 E2 80 or 81 followed by ASCII" {
    for i in 0..128 {
        var d = raw("61e2800062e2810061")
        d[3] = i; d[7] = i
        d.push_str(str.repeat("a",80)); compare(d,2,true)
    }
}
test "64 spaces errors and wide scalars across lanes" {
    let d = raw("61e280a862e38080ff61c2a062f09f98800a")
    alignments(d,31); alignments(d,2); alignments(d,16)
}
test "65 span 8160" { span(8160) }
test "66 restricted leads aborted by ASCII" {
    let d = raw("e061c280ed61e28080f061c280f461f09f9880")
    splits(d,31); alignments(d,31); assert(field("e061c280",true,2) == 2)
}
test "67 fast width every scalar" {
    for i in 0..1114112 { assert(width.fast_utf8_width(i) == width.char_width(i,true)) }
}
test "68 span 16320" { span(16320) }
test "69 empty and 1-6 byte sequences" {
    let d = raw("61c2a0e28080f09f9880f888808080fc8480808080")
    compare(Bytes.new(),4,true); splits(d,4); alignments(d,4)
}
test "70 max line invalid SIMD paths" {
    var d = Bytes.from_str(str.repeat("界\tx\n",60))
    d.push(255); d.push_str(str.repeat("a\r\tb\n",30)); d.push(240)
    compare(d,16,true); compare(d,20,true); compare(d,31,true)
}
test "71 word starts empty partial full and split" {
    assert(words.count_word_starts(0,0) == 0 && words.count_word_starts(5,0) == 2)
    assert(words.count_word_starts(-1,0) == 1 && words.count_word_starts(-1,1) == 0)
    assert(words.count_word_starts(1 << 63,0) == 1 && words.count_word_starts(7,1) == 0)
}
test "72 ASCII width paths" {
    let d = ascii(); alignments(d,16); alignments(d,19); alignments(d,31)
}
test "75 all 19 wide spaces at carry edges" {
    var n = 0
    for x in 128..12289 {
        if words.is_word_space(x) {
            var d = Bytes.new(); d.push(97); multibyte(mut d,x); d.push(98)
            alignments(d,2); n += 1
        }
    }
    assert(n == 19)
}
test "76 empty scans and chunk-split six-byte sequence" {
    var c = count.new_counts(true)
    c[0] = 3; c[1] = 7; c[6] = 2; c[4] = 9
    count.scan(mut c,Bytes.new(),31)
    assert(c[0] == 3 && c[1] == 7 && c[6] == 2 && c[4] == 9)
    expect(counts_bytes(Bytes.from_str("hello world\n"),31,true),1,2,12,12,11)
    splits(raw("61fc8480808080620a"),31)
}
test "78 unaligned max line backoff and recovery" {
    var d = Bytes.from_str(str.repeat("A",200))
    d[3] = 195; d[4] = 169; d[130] = 240
    expect(counts_bytes(d,16,true),0,0,0,200,198)
    same(chunked(d,131,16),ref_counts(d,16,true))
    same(chunked(d,159,16),ref_counts(d,16,true))
    same(chunked(d,160,16),ref_counts(d,16,true))
    for i in 0..1400 { d.push(255) }
    d.push_str(str.repeat("é",160))
    compare(d,16,true)
    alignments(Bytes.from_str(str.repeat("界😀",28)),31)
}
test "79 wide word saturation" {
    var c = count.new_counts(true); c[1] = -3
    count.scan(mut c,Bytes.from_str(str.repeat("x　",64)),2); assert(c[1] == -1)
}
test "81 every byte pair across chunk boundary" {
    var d = Bytes.zeroed(2)
    for i in 0..65536 {
        d[0] = i >> 8; d[1] = i & 255
        same(chunked(d,1,5),ref_counts(d,5,true))
    }
}
test "82 saturated chars and pending lead" {
    var c = count.new_counts(true); c[2] = -2; c[3] = -2
    count.scan(mut c,raw("f09f"),4); assert(c[7] == 2)
    count.scan(mut c,raw("988061"),4); assert(c[7] == 0 && c[2] == -1 && c[3] == -1)
}
test "86 hard widths for 2, 3 and F0 9F sequences" {
    var d = Bytes.new()
    for i in 128..65536 {
        if i < 55296 || i >= 57344 { multibyte(mut d,i) }
    }
    for i in 0x1f000..0x20000 { multibyte(mut d,i) }
    compare(d,31,true)
}
test "87 tab gaps and edge positions" {
    for i in 0..64 {
        var d = Bytes.from_str(str.repeat("x",128))
        d[i] = 9; d[127-i] = 9; d[63] = 10
        compare(d,16,true)
    }
}
test "88 fused chars and max line" {
    var d = Bytes.from_str(str.repeat("ab\t日😀\n",12)); d.push(255); d.push(226)
    splits(d,20); splits(d,31)
}
test "89 sparse UTF8 with invalid tail" {
    var d = Bytes.from_str(str.repeat(str.repeat("a",2047)+"é",10))
    d.push(255); d.push(240); compare(d,31,true); compare(d,20,true)
}
test "90 non-space leads and adjacent spaces" {
    let d = Bytes.from_str(str.repeat("é日本🙂　 ab",32))
    compare(d,2,true); compare(d,11,true)
}
test "91 sticky tabs and saturation" {
    var c = count.new_counts(true); c[6] = -9
    count.scan(mut c,Bytes.from_str(str.repeat("\t",64)+"\nabc"),16)
    assert(c[4] == -1 && c[6] == 3)
    compare(Bytes.from_str(str.repeat("\t\tX\t\n\t\t\t\tabc\n",128)),19,true)
}
