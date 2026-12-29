use std.str
use lex

test "a byte prefix may start at the end but never past it" {
    let b=Bytes.from_str("abc")
    assert(lex.slice_starts_b(b,1,"bc"))
    assert(lex.slice_starts_b(b,3,""))
    assert(!lex.slice_starts_b(b,3,"c"))
    assert(!lex.slice_starts_b(b,4,""))
    assert(lex.slice_eq_b(b,1,3,"bc"))
    assert(lex.slice_eq_b(b,3,3,""))
    assert(!lex.slice_eq_b(b,1,3,"bd"))
    assert(!lex.slice_eq_b(b,1,3,"b"))
}
test "compact token offsets never wrap a span onto earlier bytes" {
    var v: Vec[i64]=Vec.new()
    lex.push_span(mut v,4294967295,2)
    lex.push_span(mut v,4294967296,0)
    assert(v.len()==1 && v[0]/32==4294967295)
    v.clear(); lex.push_span(mut v,4294967297,1); assert(v.len()==0)
}
test "plaintext is one plain span even for a very long line" {
    let b=Bytes.from_str(str.repeat("x",500))
    var v: Vec[i64]=Vec.new(); var st: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(0,b,mut st,mut v)
    assert(v.len()==1 && v[0]==500*32)
}
test "a TOML literal ends at the first apostrophe without escapes" {
    assert(lex.toml_literal_end(Bytes.from_str("'a''b'"),0)==3)
    assert(lex.toml_literal_end(Bytes.from_str("'a\\'b'"),0)==4)
    var v: Vec[i64]=Vec.new(); var st: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(11,Bytes.from_str("x = 'a''''b"),mut st,mut v)
    assert(st[0]==7)
    var other: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(11,Bytes.from_str("x = 'a''b'"),mut other,mut v)
    assert(other[0]==0)
}
test "cfamily char literals decode multi-byte UTF-8 and reject invalid sequences" {
    assert(lex.cfam_skip_char(Bytes.from_str("'é'"),0)==4)
    assert(lex.cfam_skip_char(Bytes.from_str("'中'"),0)==5)
    assert(lex.cfam_skip_char(Bytes.from_str("'😀'"),0)==6)
    assert(lex.cfam_skip_char(Bytes.from_str("'\xc3"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'\xc3'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'\xe4\xb8'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'\x80'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'\xc0\xaf'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'\xed\xa0\x80'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'é"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'éa'"),0)==1)
    assert(lex.cfam_skip_char(Bytes.from_str("'éé'"),0)==1)
    var v: Vec[i64]=Vec.new(); var st: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(7,Bytes.from_str("char32_t c = 'é';"),mut st,mut v)
    assert(v[v.len()-2]==17*32+6 && v[v.len()-1]%32==11)
    lex.lex_line(8,Bytes.from_str("1'000"),mut st,mut v)
    for token in v { assert(token%32!=6) }
}
test "oversized delimiter lengths saturate and full hashes still close matching tags" {
    let tag=str.repeat("a",256)
    var v: Vec[i64]=Vec.new(); var st: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(13,Bytes.from_str("cat <<"+tag),mut st,mut v)
    lex.lex_line(13,Bytes.from_str("body"),mut st,mut v)
    assert(st[4]==255)
    lex.lex_line(13,Bytes.from_str(tag),mut st,mut v)
    assert(st[0]==0)
    let dollar=Bytes.from_str("\x24"+tag+"\x24")
    lex.lex_line(14,dollar,mut st,mut v)
    lex.lex_line(14,Bytes.from_str("body"),mut st,mut v)
    assert(st[0]==14 && st[3]==255)
    lex.lex_line(14,dollar,mut st,mut v)
    assert(st[0]==0)
    var yaml: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(10,Bytes.from_str(str.repeat(" ",65536)+"key: |"),mut yaml,mut v)
    assert(yaml[2]==65535)
    var rust: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(1,Bytes.from_str("r"+str.repeat("#",65536)+"\""),mut rust,mut v)
    lex.lex_line(1,Bytes.from_str("\""),mut rust,mut v)
    assert(rust[2]==65535)
    var md: Vec[i64]=Vec.zeroed(16)
    lex.lex_line(12,Bytes.from_str(str.repeat("~",65536)),mut md,mut v)
    lex.lex_line(12,Bytes.from_str("~~~"),mut md,mut v)
    assert(md[13]==126*65536+65535)
}
