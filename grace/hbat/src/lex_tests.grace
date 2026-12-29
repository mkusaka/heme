use std.str
use lex
fn normal() -> Vec[i64] { var v: Vec[i64]=Vec.zeroed(16); v }
fn is_normal(s: Vec[i64]) -> bool { for n in s { if n!=0 { return false } }; true }
fn copy_state(s: Vec[i64]) -> Vec[i64] {
    var t=normal()
    for j in 0..16 { t[j]=s[j] }
    t
}
fn assert_spans_tile(line: str,spans: Vec[i64]) {
    var prev=0
    for sp in spans { assert(sp/32>prev); prev=sp/32 }
    assert(prev==str.len(line))
}
fn span_kind_at(spans: Vec[i64],at: i64) -> i64 {
    for sp in spans { if sp/32>at { return sp%32 } }
    -1
}
fn assert_bx_kind_at(spans: Vec[i64],at: i64,k: i64) { assert(span_kind_at(spans,at)==k) }
fn assert_bx_whole(line: str,spans: Vec[i64],k: i64) {
    assert_spans_tile(line,spans); assert(spans.len()==1); assert(spans[0]%32==k)
}
fn bx_kind_covers(spans: Vec[i64],lo: i64,hi: i64,k: i64) -> bool {
    for i in lo..hi { if span_kind_at(spans,i)!=k { return false } }; true
}
fn bx_next(lang: i64,line: str,mut state: Vec[i64]) -> Vec[i64] {
    var spans: Vec[i64]=Vec.new()
    let b=Bytes.from_str(line)
    var mirror=copy_state(state)
    lex.scan_state_only(lang,b,mut mirror,mut spans)
    lex.lex_line(lang,b,mut state,mut spans)
    for i in 0..16 { assert(mirror[i]==state[i]) }
    assert_spans_tile(line,spans)
    spans
}
fn bx_one(lang: i64,line: str) -> Vec[i64] {
    var state=normal()
    bx_next(lang,line,mut state)
}
fn multiline(lang: i64,lines: str) -> Vec[i64] {
    var state=normal()
    let v=str.split(lines,"\x01")
    for j in 0..v.len() { let spans=bx_next(lang,v.get(j),mut state) }
    state
}
fn assert_js_balanced(s: Vec[i64]) { assert(s[0]==0); assert(s[7]==0 && s[8]==0) }

// Blood line 94
test "TokenSpan lists tile a line and name the span covering a byte" {
    let spans = bx_one(1, "let x = 1;")
    assert_spans_tile("let x = 1;", spans)
    assert(spans.len() == 6)
    assert_bx_kind_at(spans, 0, 2)
    assert_bx_kind_at(spans, 8, 8)
    assert_bx_kind_at(spans, 9, 11)
    assert(span_kind_at(spans, 10) == -1)
    assert_bx_whole("plain", bx_one(0, "plain"), 0)
    assert_bx_whole("// note", bx_one(1, "// note"), 1)
}

// Blood line 105
test "an empty line has no spans while a blank line is plain text" {
    let empty = bx_one(0, "")
    assert(empty.len() == 0)
    assert_spans_tile("", empty)
    let blank = bx_one(5, "   ")
    assert(blank.len() == 1)
    assert(bx_kind_covers(blank, 0, 3, 0))
}

// Blood line 113
test "the multi-line checker matches scan_state_only across every carried construct" {
    assert(is_normal(multiline(1,"/* outer"+"\x01"+"still */ let x = 1;")))
    let open = multiline(7,"/* head"+"\x01"+"body"+"\x01"+"tail")
    assert(open[0] == 1)
    assert(open[2] == 0)
    assert(is_normal(multiline(2,"r#\"open"+"\x01"+"tail\"#")))
    assert(is_normal(multiline(8,"\"open\\"+"\x01"+"tail\"")))
    assert(multiline(4,"`head \x24{"+"\x01"+"x"+"\x01"+"} tail`")[0] == 0)
    assert(multiline(17,".x { /*"+"\x01"+"*/ color: blue;"+"\x01"+"}")[0] == 0)
    assert(multiline(15,"<a href=\"a"+"\x01"+"b\">")[0] == 0)
    assert(is_normal(multiline(9,"{"+"\x01"+"  \"a\": 1"+"\x01"+"}")))
    assert(is_normal(multiline(10,"text: |"+"\x01"+"  one"+"\x01"+"next: 1")))
    assert(is_normal(multiline(11,"a = \"\"\"one"+"\x01"+"two\"\"\"")))
    assert(is_normal(multiline(12,"```rust"+"\x01"+"fn f() {}"+"\x01"+"```")))
}

// Blood line 128
test "shell comments and expansions hide only quotes within their own boundaries" {
    assert(multiline(13,"echo foo#bar \"x")[0] == 9)
    assert(is_normal(multiline(13,"echo foo#bar \"x"+"\x01"+"tail\"")))
    assert(is_normal(multiline(13,"echo foo #bar \"x")))
    assert(multiline(13,"x=\x24(echo \"hi")[0] == 9)
    assert(is_normal(multiline(13,"x=\x24(echo \"hi"+"\x01"+"there\")")))
    assert(is_normal(multiline(13,"x=`echo 'hi`")))
    assert(multiline(13,"echo \"\x24(echo \"hi)")[0] == 9)
}

// Blood line 148
test "an embedded YAML hash stays in the plain value until a separated comment" {
    var state=copy_state(normal())
    let spans=bx_next(10,"key: a#b | # rest",mut state)
    assert(is_normal(state))
    assert_bx_kind_at(spans, 6, 0)
    assert_bx_kind_at(spans, 9, 0)
    assert_bx_kind_at(spans, 11, 1)
    assert(is_normal(multiline(10,"key: a#b |"+"\x01"+"  body")))
    assert(is_normal(multiline(10,"key: a #b |")))
    assert(is_normal(multiline(10,"key: |#literal")))
}

// Blood line 158
test "SQL identifier quotes hide comment openers but not the following tokens" {
    var state=copy_state(normal())
    let spans=bx_next(14,"SELECT `a/*` FROM t",mut state)
    assert(is_normal(state))
    assert(bx_kind_covers(spans, 7, 12, 13))
    assert(multiline(14,"SELECT `a``/*` FROM t /*"+"\x01"+"body")[0] == 1)
    assert(is_normal(multiline(14,"SELECT \"a\"\"/*\" FROM t")))
}

// Blood line 165
test "a web block comment opener at end of line owns both bytes" {
    var list4: Vec[i64]=Vec.new()
    list4.push(4)
    list4.push(3)
    list4.push(17)
    for ixlist4 in 0..list4.len() {
    let lang=list4[ixlist4]
    var state=copy_state(normal())
    let spans=bx_next(lang,"x /*",mut state)
    assert(state[0] == 1)
    assert_bx_kind_at(spans, 1, 0)
    assert(bx_kind_covers(spans, 2, 4, 1))
    var closed=copy_state(state)
    let tail=bx_next(lang,"*/",mut closed)
    assert(closed[0] == 0)
    if lang != 17 { assert(closed[6] == 2) }
    assert_bx_whole("*/", tail, 1)
    }
}

// Blood line 196
test "every compiled lexer leaves an empty line empty and a blank line plain" {
    for lang in 0..24 {
    let empty = bx_one(lang, "")
    assert(empty.len() == 0)
    let blank = bx_one(lang, "   ")
    assert(blank.len() == 1)
    assert(bx_kind_covers(blank, 0, 3, 0))
    }
}

// Blood line 206
test "rust keywords control words and primitive types split by kind" {
    let line = bx_one(1, "pub fn main() -> u64 { 42 }")
    assert_bx_kind_at(line, 0, 2)
    assert_bx_kind_at(line, 4, 2)
    assert_bx_kind_at(line, 7, 5)
    assert_bx_kind_at(line, 17, 4)
    assert_bx_kind_at(line, 23, 8)
    let flow = bx_one(1, "if x == 0 { return; }")
    assert_bx_kind_at(flow, 0, 3)
    assert_bx_kind_at(flow, 12, 3)
}

// Blood line 217
test "rust nested block comments run to the outermost closer" {
    let spans = bx_one(1, "/* outer /* inner */ still */ code")
    assert(spans.len() == 2)
    assert_bx_kind_at(spans, 0, 1)
    assert_bx_kind_at(spans, 21, 1)
    assert_bx_kind_at(spans, 28, 1)
    assert_bx_kind_at(spans, 29, 0)
    assert_bx_kind_at(spans, 30, 0)
}

// Blood line 226
test "rust raw strings keep interior quotes and continue on the next line" {
    var st1=copy_state(normal())
    let sp1=bx_next(1,"let s = r#\"hello ",mut st1)
    assert(st1[0] == 2)
    assert(st1[2] == 1)
    assert_bx_kind_at(sp1, 8, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(1,"\"world\"\"#;",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 0, 6)
    assert_bx_kind_at(sp2, 8, 6)
    assert_bx_kind_at(sp2, 9, 11)
}

// Blood line 237
test "rust lifetimes are variables while char literals are strings" {
    let spans = bx_one(1, "fn f<'a>(x: &'a str) -> 'x' {")
    assert_bx_kind_at(spans, 5, 15)
    assert_bx_kind_at(spans, 6, 15)
    assert_bx_kind_at(spans, 13, 15)
    assert_bx_kind_at(spans, 24, 6)
    assert_bx_kind_at(spans, 25, 6)
    let esc = bx_one(1, "'\\n'")
    assert_bx_kind_at(esc, 0, 6)
    assert_bx_kind_at(esc, 1, 7)
    assert_bx_kind_at(esc, 2, 7)
    assert_bx_kind_at(esc, 3, 6)
}

// Blood line 250
test "rust raw string prefixes must start a token even on skipped lines" {
    assert(is_normal(multiline(1,"abcr\"x")))
    assert(is_normal(multiline(1,"'r\"")))
    assert(is_normal(multiline(1,"123r\"x")))
    assert(multiline(1,"#[cfg(/* open")[0] == 1)
    assert(multiline(1,"#[doc = r#\"open")[0] == 2)
    assert(is_normal(multiline(1,"#[doc = \"/*\"]")))
    assert(is_normal(multiline(7,"#include <x/*y>")))
}

// Blood line 259
test "rust attributes and macro invocations frame their payload" {
    let spans = bx_one(1, "#[derive(Debug)] println!(\"hi\");")
    assert_bx_kind_at(spans, 0, 12)
    assert_bx_kind_at(spans, 15, 12)
    assert_bx_kind_at(spans, 17, 5)
    assert_bx_kind_at(spans, 24, 10)
    assert_bx_kind_at(spans, 26, 6)
}

// Blood line 267
test "rust numeric and constant literals carry their own kinds" {
    let spans = bx_one(1, "let a = 0xFF; let b = 1_000; let c = 3.14;")
    assert_bx_kind_at(spans, 8, 8)
    assert_bx_kind_at(spans, 22, 8)
    assert_bx_kind_at(spans, 37, 8)
    let consts = bx_one(1, "let o = Some(true);")
    assert_bx_kind_at(consts, 8, 9)
    assert_bx_kind_at(consts, 13, 9)
}

// Blood line 276
test "rust block comments and strings carry state when they never close" {
    var cst=copy_state(normal())
    let csp=bx_next(1,"/* never closed",mut cst)
    assert(cst[0] == 1)
    assert(cst[2] == 1)
    assert_bx_kind_at(csp, 0, 1)
    var sst=copy_state(normal())
    let ssp=bx_next(1,"\"never closed",mut sst)
    assert(sst[0] == 0)
    assert_bx_kind_at(ssp, 0, 6)
}

// Blood line 285
test "blood attributes namespaces and derived structs split at their keywords" {
    let spans = bx_one(2, "@derive(Eq) namespace bbat")
    assert_bx_kind_at(spans, 0, 12)
    assert_bx_kind_at(spans, 7, 11)
    assert_bx_kind_at(spans, 8, 4)
    assert_bx_kind_at(spans, 12, 2)
    let decl = bx_one(2, "@derive(Copy) struct Foo")
    assert_bx_kind_at(decl, 0, 12)
    assert_bx_kind_at(decl, 8, 4)
    assert_bx_kind_at(decl, 14, 2)
    assert_bx_kind_at(decl, 21, 4)
}

// Blood line 297
test "blood linear provide needs and fails read as keywords" {
    let spans = bx_one(2, "linear fn take(fd: Fd) -> Fd { fd }")
    assert_bx_kind_at(spans, 0, 2)
    assert_bx_kind_at(spans, 10, 5)
    assert_bx_kind_at(spans, 19, 4)
    assert_bx_kind_at(spans, 26, 4)
    let clauses = bx_one(2, "fn load() needs { Fs } fails { Io } { () }")
    assert_bx_kind_at(clauses, 10, 2)
    assert_bx_kind_at(clauses, 18, 4)
    assert_bx_kind_at(clauses, 23, 2)
}

// Blood line 308
test "blood byte strings escaped chars hex and underscore numbers keep their kinds" {
    let bytes = bx_one(2, "b\"bytes\\n\"")
    assert_bx_kind_at(bytes, 0, 6)
    assert_bx_kind_at(bytes, 7, 7)
    assert_bx_kind_at(bytes, 9, 6)
    let ch = bx_one(2, "'\\n'")
    assert_bx_kind_at(ch, 0, 6)
    assert_bx_kind_at(ch, 1, 7)
    let nums = bx_one(2, "0xFF 16_777_216")
    assert_bx_kind_at(nums, 0, 8)
    assert_bx_kind_at(nums, 5, 8)
}

// Blood line 320
test "blood has no block comments while line and doc comments run on" {
    let spans = bx_one(2, "/* fn */ // note")
    assert(bx_kind_covers(spans, 0, 2, 10))
    assert(bx_kind_covers(spans, 3, 5, 2))
    assert(bx_kind_covers(spans, 6, 8, 10))
    assert(bx_kind_covers(spans, 9, 16, 1))
    var open_st=copy_state(normal())
    let open_sp=bx_next(2,"/* unclosed",mut open_st)
    assert(is_normal(open_st))
    assert(bx_kind_covers(open_sp, 0, 2, 10))
    assert(bx_kind_covers(open_sp, 3, 11, 0))
    assert_bx_whole("// note", bx_one(2, "// note"), 1)
    assert_bx_whole("/// doc", bx_one(2, "/// doc"), 1)
}

// Blood line 333
test "blood distinguishes the wildcard from named and escaped identifiers" {
    let params = bx_one(2, "|_, _name, r#_|")
    assert_bx_kind_at(params, 1, 2)
    assert(bx_kind_covers(params, 4, 9, 0))
    assert(bx_kind_covers(params, 11, 14, 0))
    assert_bx_whole("r#fn", bx_one(2, "r#fn"), 0)
    assert(bx_kind_covers(bx_one(2, "r#fn()"), 0, 4, 5))
}

// Blood line 341
test "blood canonical keywords, scalars, booleans and radix literals match compiler" {
    var listLIT0=StrVec.new()
    listLIT0.push("pub")
    listLIT0.push("dyn")
    listLIT0.push("from")
    listLIT0.push("quote")
    listLIT0.push("bundle")
    listLIT0.push("default")
    listLIT0.push("shareable")
    for ixlistLIT0 in 0..listLIT0.len() {
    let word=listLIT0.get(ixlistLIT0)
    let spans = bx_one(2, word)
    assert_bx_whole(word, spans, 2)
    }
    var listLIT7=StrVec.new()
    listLIT7.push("all")
    listLIT7.push("fork")
    listLIT7.push("race")
    listLIT7.push("scope")
    listLIT7.push("errdefer")
    for ixlistLIT7 in 0..listLIT7.len() {
    let word=listLIT7.get(ixlistLIT7)
    let spans = bx_one(2, word)
    assert_bx_whole(word, spans, 3)
    }
    var listLIT12=StrVec.new()
    listLIT12.push("simd")
    listLIT12.push("buf")
    listLIT12.push("bool")
    listLIT12.push("str")
    listLIT12.push("u8")
    listLIT12.push("u16")
    listLIT12.push("u32")
    listLIT12.push("u64")
    listLIT12.push("i8")
    listLIT12.push("i16")
    listLIT12.push("i32")
    listLIT12.push("i64")
    listLIT12.push("f16")
    listLIT12.push("f32")
    listLIT12.push("f64")
    for ixlistLIT12 in 0..listLIT12.len() {
    let ty=listLIT12.get(ixlistLIT12)
    let spans = bx_one(2, ty)
    assert_bx_whole(ty, spans, 4)
    }
    var listLIT27=StrVec.new()
    listLIT27.push("u128")
    listLIT27.push("i128")
    listLIT27.push("f128")
    for ixlistLIT27 in 0..listLIT27.len() {
    let phantom=listLIT27.get(ixlistLIT27)
    let spans = bx_one(2, phantom)
    assert_bx_whole(phantom, spans, 0)
    }
    var listLIT30=StrVec.new()
    listLIT30.push("true")
    listLIT30.push("false")
    for ixlistLIT30 in 0..listLIT30.len() {
    let lit=listLIT30.get(ixlistLIT30)
    let spans = bx_one(2, lit)
    assert_bx_whole(lit, spans, 9)
    }
    var listLIT32=StrVec.new()
    listLIT32.push("0b1010")
    listLIT32.push("0o755")
    listLIT32.push("0XFF")
    listLIT32.push("0B11")
    listLIT32.push("0O17")
    for ixlistLIT32 in 0..listLIT32.len() {
    let num=listLIT32.get(ixlistLIT32)
    let spans = bx_one(2, num)
    assert_bx_whole(num, spans, 8)
    }
}

// Blood line 367
test "blood rejects hash-bracket attributes while rust and c keep their own rules" {
    let outer = bx_one(2, "#[derive(Copy)]")
    assert_bx_kind_at(outer, 0, 10)
    assert_bx_kind_at(outer, 1, 11)
    assert(bx_kind_covers(outer, 2, 8, 5))
    let inner = bx_one(2, "#![allow(all)]")
    assert(bx_kind_covers(inner, 0, 2, 10))
    assert_bx_kind_at(inner, 2, 11)
    let rs_attr = bx_one(1, "#[derive(Copy)]")
    assert_bx_whole("#[derive(Copy)]", rs_attr, 12)
    var rs_st=copy_state(normal())
    let rs_sp=bx_next(1,"/* outer",mut rs_st)
    assert(rs_st[0] == 1 && rs_st[2] == 1)
    assert(bx_kind_covers(rs_sp, 0, 8, 1))
    var c_st=copy_state(normal())
    let c_sp=bx_next(7,"/* note",mut c_st)
    assert(c_st[0] == 1)
    assert(bx_kind_covers(c_sp, 0, 7, 1))
    var listLIT6=StrVec.new()
    listLIT6.push("u128")
    listLIT6.push("i128")
    listLIT6.push("f128")
    for ixlistLIT6 in 0..listLIT6.len() {
    let ty=listLIT6.get(ixlistLIT6)
    let spans = bx_one(1, ty)
    assert_bx_whole(ty, spans, 4)
    }
}

// Blood line 388
test "c include and define directives expose their directives and paths" {
    let inc = bx_one(7, "#include <stdio.h>")
    assert_bx_kind_at(inc, 0, 12)
    assert_bx_kind_at(inc, 9, 6)
    assert_bx_kind_at(inc, 17, 6)
    let def = bx_one(7, "#define MAX 42")
    assert_bx_kind_at(def, 0, 12)
    assert_bx_kind_at(def, 8, 9)
    assert_bx_kind_at(def, 12, 8)
}

// Blood line 398
test "c block comments continue across lines while escapes and numbers split by kind" {
    var st1=copy_state(normal())
    let sp1=bx_next(7,"int a = 1; /* open",mut st1)
    assert_bx_kind_at(sp1, 10, 0)
    assert_bx_kind_at(sp1, 11, 1)
    var st2=copy_state(st1)
    let sp2=bx_next(7,"still inside",mut st2)
    assert(bx_kind_covers(sp2, 0, 12, 1))
    var st3=copy_state(st2)
    let sp3=bx_next(7,"close */ int b = 2;",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 1)
    assert_bx_kind_at(sp3, 9, 4)
    let call = bx_one(7, "printf(\"hi\\n\");")
    assert_bx_kind_at(call, 0, 5)
    assert_bx_kind_at(call, 7, 6)
    assert_bx_kind_at(call, 10, 7)
    let nums = bx_one(7, "int x = 0x1F + 3.14f;")
    assert_bx_kind_at(nums, 8, 8)
    assert_bx_kind_at(nums, 15, 8)
}

// Blood line 416
test "a c string that ends in a backslash stays open for the next line" {
    var st1=copy_state(normal())
    let sp1=bx_next(7,"\"open\\",mut st1)
    assert(st1[0] == 5)
    assert_bx_kind_at(sp1, 0, 6)
    assert_bx_kind_at(sp1, 5, 7)
    var st2=copy_state(st1)
    let sp2=bx_next(7,"tail\"",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 0, 6)
    assert_bx_kind_at(sp2, 4, 6)
}

// Blood line 426
test "c++ templates classes and std types keep their kinds" {
    let tpl = bx_one(8, "template <typename T> class Vec2 {")
    assert_bx_kind_at(tpl, 0, 2)
    assert_bx_kind_at(tpl, 10, 2)
    assert_bx_kind_at(tpl, 22, 2)
    assert_bx_kind_at(tpl, 28, 4)
    let vec = bx_one(8, "std::vector<int> v;")
    assert_bx_kind_at(vec, 0, 4)
    assert_bx_kind_at(vec, 5, 4)
    assert_bx_kind_at(vec, 12, 4)
}

// Blood line 437
test "a c++ raw string swallows its delimiter, quotes and parens" {
    let raw = bx_one(8, "auto s = R\"x(a)\"b)x\";")
    assert_bx_kind_at(raw, 9, 6)
    assert_bx_kind_at(raw, 10, 6)
    assert_bx_kind_at(raw, 14, 6)
    assert_bx_kind_at(raw, 16, 6)
    assert_bx_kind_at(raw, 19, 6)
    assert_bx_kind_at(raw, 20, 11)
    let prefixed = bx_one(8, "auto w = LR\"(tab\t)\" ;")
    assert_bx_kind_at(prefixed, 9, 6)
    assert_bx_kind_at(prefixed, 14, 6)
    assert_bx_kind_at(prefixed, 18, 6)
    let c_line = bx_one(7, "auto s = R\"x(a)\"b)x\";")
    assert_bx_kind_at(c_line, 9, 4)
    assert_bx_kind_at(c_line, 16, 0)
    let max16 = bx_one(8, "auto a = R\"0123456789abcdef(q\"r)0123456789abcdef\";")
    assert_bx_kind_at(max16, 9, 6)
    assert_bx_kind_at(max16, 30, 6)
    let over17 = bx_one(8, "auto b = R\"0123456789abcdefg(q\"r)0123456789abcdefg\";")
    assert_bx_kind_at(over17, 9, 4)
    assert_bx_kind_at(over17, 31, 0)
}

// Blood line 459
test "go raw strings continue across lines inside backticks" {
    var st1=copy_state(normal())
    let sp1=bx_next(6,"s := `line one",mut st1)
    assert(st1[0] == 3)
    assert_bx_kind_at(sp1, 0, 0)
    assert_bx_kind_at(sp1, 5, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(6,"line two`",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 0, 6)
    assert_bx_kind_at(sp2, 8, 6)
}

// Blood line 469
test "go func defer chan nil and block comments keep their kinds" {
    let fn_line = bx_one(6, "func main() { defer f() }")
    assert_bx_kind_at(fn_line, 0, 2)
    assert_bx_kind_at(fn_line, 14, 3)
    assert_bx_kind_at(fn_line, 20, 5)
    let vars = bx_one(6, "var c chan int = nil")
    assert_bx_kind_at(vars, 6, 4)
    assert_bx_kind_at(vars, 11, 4)
    assert_bx_kind_at(vars, 17, 9)
    let comment = bx_one(6, "/* note */ x := 1")
    assert_bx_kind_at(comment, 0, 1)
    assert_bx_kind_at(comment, 10, 0)
}

// Blood line 482
test "zig builtins comptime orelse null and types keep their kinds" {
    let imp = bx_one(21, "const std = @import(\"std\");")
    assert_bx_kind_at(imp, 0, 2)
    assert_bx_kind_at(imp, 12, 12)
    assert_bx_kind_at(imp, 20, 6)
    let ct = bx_one(21, "const x = comptime fetch() orelse null;")
    assert_bx_kind_at(ct, 10, 2)
    assert_bx_kind_at(ct, 27, 10)
    assert_bx_kind_at(ct, 34, 9)
    let add = bx_one(21, "fn add(a: u64, b: u64) u64")
    assert_bx_kind_at(add, 3, 5)
    assert_bx_kind_at(add, 10, 4)
    assert_bx_kind_at(add, 18, 4)
}

// Blood line 496
test "zig multiline string lines are one string span" {
    let indented = bx_one(21, "    \\\\line one")
    assert_bx_kind_at(indented, 0, 0)
    assert_bx_kind_at(indented, 4, 6)
    assert_bx_whole("\\\\raw", bx_one(21, "\\\\raw"), 6)
}

// Blood line 502
test "java annotations public class int literals and comments keep their kinds" {
    let cls = bx_one(22, "@Override public class Main {")
    assert_bx_kind_at(cls, 0, 12)
    assert_bx_kind_at(cls, 10, 2)
    assert_bx_kind_at(cls, 17, 2)
    assert_bx_kind_at(cls, 23, 4)
    let body = bx_one(22, "/* note */ int x = 42;")
    assert_bx_kind_at(body, 0, 1)
    assert_bx_kind_at(body, 11, 4)
    assert_bx_kind_at(body, 19, 8)
}

// Blood line 513
test "java text blocks close only after an even run of backslashes" {
    assert(multiline(22,"\"\"\""+"\x01"+"\\\"\"\"")[0] == 4)
    assert(is_normal(multiline(22,"\"\"\""+"\x01"+"\\\\\"\"\"")))
}

// Blood line 517
test "java text blocks continue across lines" {
    var st1=copy_state(normal())
    let sp1=bx_next(22,"String s = \"\"\"",mut st1)
    assert(st1[0] == 4)
    assert_bx_kind_at(sp1, 11, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(22,"  text block",mut st2)
    assert(bx_kind_covers(sp2, 0, 12, 6))
    var st3=copy_state(st2)
    let sp3=bx_next(22,"\"\"\"",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 6)
}

// Blood line 572
test "JS and TS regex bodies cannot open comments or hide a real comment" {
    var list4: Vec[i64]=Vec.new()
    list4.push(4)
    list4.push(3)
    for ixlist4 in 0..list4.len() {
    let lang=list4[ixlist4]
    var done=copy_state(normal())
    let spans=bx_next(lang,"const r = /[/*]/gi; x",mut done)
    assert_js_balanced(done)
    assert(done[6] == 2)
    assert(bx_kind_covers(spans, 10, 18, 6))
    assert_bx_kind_at(spans, 18, 11)
    var opened=copy_state(done)
    let more=bx_next(lang,"return /[//]/; /* real",mut opened)
    assert(bx_kind_covers(more, 7, 13, 6))
    assert_bx_kind_at(more, 15, 1)
    assert(opened[0] == 1)
    assert_js_balanced(multiline(lang,"/a\\/[/*]/.test(s)"+"\x01"+"x = /* note */ /[/*]/"))
    assert(multiline(lang,"x / y /* real"+"\x01"+"body")[0] == 1)
    assert_js_balanced(multiline(lang,"`x\x24{/[/*]/.test(s)}`"))
    var listLIT7=StrVec.new()
    listLIT7.push("typeof")
    listLIT7.push("void")
    listLIT7.push("delete")
    listLIT7.push("in")
    listLIT7.push("of")
    listLIT7.push("case")
    listLIT7.push("throw")
    listLIT7.push("yield")
    listLIT7.push("await")
    listLIT7.push("new")
    for ixlistLIT7 in 0..listLIT7.len() {
    let word=listLIT7.get(ixlistLIT7)
    var state=copy_state(done)
    let _=bx_next(lang,""+word+" /[/*]/",mut state)
    assert(state[0] == 0 && state[6] == 2)
    }
    let div = bx_one(lang, "obj.return / a / b")
    assert_bx_kind_at(div, 11, 10)
    assert_bx_kind_at(div, 15, 10)
    }
}

// Blood line 682
test "a jsx expression island restores its depth across interpolations and regexes" {
    var list4: Vec[i64]=Vec.new()
    list4.push(4)
    list4.push(3)
    for ixlist4 in 0..list4.len() {
    let lang=list4[ixlist4]
    let piped = "<div title={`\x24{a} \x24{b} -> c`} />"
    var piped_state=copy_state(normal())
    let piped_spans=bx_next(lang,piped,mut piped_state)
    assert_js_balanced(piped_state)
    assert_bx_kind_at(piped_spans, 13, 11)
    assert_bx_kind_at(piped_spans, 16, 11)
    assert_bx_kind_at(piped_spans, 21, 11)
    assert_bx_kind_at(piped_spans, 24, 6)
    assert_bx_kind_at(piped_spans, 27, 6)
    assert_bx_kind_at(piped_spans, 28, 11)
    assert_bx_kind_at(piped_spans, piped.len() - 1, 11)
    let compared = "<div x={fn(`a\x24{b}`, c > d)} />"
    var cmp_state=copy_state(normal())
    let cmp_spans=bx_next(lang,compared,mut cmp_state)
    assert_js_balanced(cmp_state)
    assert_bx_kind_at(cmp_spans, 11, 6)
    assert_bx_kind_at(cmp_spans, 17, 6)
    assert_bx_kind_at(cmp_spans, 22, 11)
    assert_bx_kind_at(cmp_spans, 26, 11)
    assert_bx_kind_at(cmp_spans, compared.len() - 1, 11)
    let styled = "<div style={{ width: `\x24{w}px`, top: `\x24{t}px` }} />"
    var style_state=copy_state(normal())
    let style_spans=bx_next(lang,styled,mut style_state)
    assert_js_balanced(style_state)
    assert_bx_kind_at(style_spans, 22, 11)
    assert_bx_kind_at(style_spans, 28, 6)
    assert_bx_kind_at(style_spans, 36, 6)
    assert_bx_kind_at(style_spans, 43, 6)
    assert_bx_kind_at(style_spans, 45, 11)
    assert_bx_kind_at(style_spans, 46, 11)
    assert_bx_kind_at(style_spans, styled.len() - 1, 11)
    let regexed = "<a href={u.replace(/^https?:\\/\\//, \"\")} id=\"k\">x</a>;"
    var rx_state=copy_state(normal())
    let rx_spans=bx_next(lang,regexed,mut rx_state)
    assert_js_balanced(rx_state)
    assert_bx_kind_at(rx_spans, 40, 14)
    assert_bx_kind_at(rx_spans, regexed.len() - 1, 11)
    }
}

// Blood line 758
test "JS slash context survives identifiers, non-null assertions, newlines and comments" {
    var list4: Vec[i64]=Vec.new()
    list4.push(4)
    list4.push(3)
    for ixlist4 in 0..list4.len() {
    let lang=list4[ixlist4]
    var listLIT0=StrVec.new()
    listLIT0.push("from")
    listLIT0.push("type")
    listLIT0.push("module")
    listLIT0.push("async")
    listLIT0.push("declare")
    listLIT0.push("readonly")
    listLIT0.push("override")
    listLIT0.push("abstract")
    listLIT0.push("namespace")
    listLIT0.push("get")
    listLIT0.push("set")
    listLIT0.push("as")
    listLIT0.push("is")
    listLIT0.push("keyof")
    listLIT0.push("infer")
    listLIT0.push("satisfies")
    for ixlistLIT0 in 0..listLIT0.len() {
    let word=listLIT0.get(ixlistLIT0)
    var state=copy_state(normal())
    let _=bx_next(lang,"const x = "+word+" / 2 /* open comment",mut state)
    assert(state[0] == 1)
    }
    var unusedState=copy_state(normal())
    let div=bx_next(lang,"const y = from / to / 2",mut unusedState)
    assert_bx_kind_at(div, 15, 10)
    assert_bx_kind_at(div, 20, 10)
    assert(multiline(lang,"const x = total"+"\x01"+"  / count /* open comment")[0] == 1)
    assert(multiline(lang,"const x = total /* note"+"\x01"+"*/ / count /* open comment")[0] == 1)
    assert(multiline(lang,"foo() / 2 /* open comment")[0] == 1)
    assert(multiline(lang,"const x = {} / 2 /* open comment")[0] == 1)
    }
    assert(multiline(3,"map.get(k)! / 2 /* open comment")[0] == 1)
    assert(multiline(3,"!/[/*]/.test(s)")[0] == 0)
}

// Blood line 776
test "a JS condition or statement block can be followed by a regex statement" {
    var list4: Vec[i64]=Vec.new()
    list4.push(4)
    list4.push(3)
    for ixlist4 in 0..list4.len() {
    let lang=list4[ixlist4]
    var listLIT0=StrVec.new()
    listLIT0.push("if (cond)")
    listLIT0.push("if (a) { init() }")
    listLIT0.push("while (ok())")
    listLIT0.push("for (;;)")
    listLIT0.push("with (obj)")
    for ixlistLIT0 in 0..listLIT0.len() {
    let prefix=listLIT0.get(ixlistLIT0)
    var state=copy_state(normal())
    let spans=bx_next(lang,""+prefix+" /[/*]/.test(s)",mut state)
    assert_js_balanced(state)
    assert(bx_kind_covers(spans, str.len(prefix) + 1, str.len(prefix) + 7, 6))
    }
    var done=copy_state(normal())
    let glued=bx_next(lang,"if (a) { init() }/[/*]/.test(s)",mut done)
    assert_js_balanced(done)
    assert(bx_kind_covers(glued, 17, 23, 6))
    assert_js_balanced(multiline(lang,"if (ok("+"\x01"+"x)) {"+"\x01"+"init()"+"\x01"+"}"+"\x01"+"/[/*]/.test(s)"))
    }
}

// Blood line 789
test "typescript interface type and async declarations keep their kinds" {
    let iface = bx_one(3, "interface Row { readonly id: number }")
    assert_bx_kind_at(iface, 0, 2)
    assert_bx_kind_at(iface, 10, 4)
    assert_bx_kind_at(iface, 16, 2)
    assert_bx_kind_at(iface, 25, 0)
    assert_bx_kind_at(iface, 29, 4)
    let alias = bx_one(3, "type Id = string;")
    assert_bx_kind_at(alias, 0, 2)
    assert_bx_kind_at(alias, 5, 4)
    assert_bx_kind_at(alias, 10, 4)
    let fn_line = bx_one(3, "async function load(): Promise<void> {}")
    assert_bx_kind_at(fn_line, 0, 2)
    assert_bx_kind_at(fn_line, 6, 2)
    assert_bx_kind_at(fn_line, 15, 5)
    assert_bx_kind_at(fn_line, 23, 4)
}

// Blood line 842
test "deep templates unwind overflow before restoring an outer object's brace depth" {
    var inner=copy_state(normal())
    let _=bx_next(4,"`a\x24{`b\x24{`c\x24{`d\x24{{key:`e\x24{`f\x24{1}`",mut inner)
    assert(inner[0] == 19)
    assert(inner[2] == 1)
    var outer=copy_state(inner)
    let _=bx_next(4,"}`",mut outer)
    assert(outer[0] == 19)
    assert(outer[2] == 2)
    var done=copy_state(outer)
    let spans=bx_next(4,"}}`}`}`}`; const x = 1",mut done)
    assert(done[0] == 0 && done[6] == 2)
    assert(done[2] == 0 && done[12] == 0)
    assert_bx_kind_at(spans, 11, 2)
}

// Blood line 854
test "a typescript template literal nests interpolations across lines" {
    var st1=copy_state(normal())
    let sp1=bx_next(3,"const msg = `hello ",mut st1)
    assert(st1[0] == 18)
    assert_bx_kind_at(sp1, 0, 2)
    assert_bx_kind_at(sp1, 12, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(3,"\x24{name}, hi",mut st2)
    assert_bx_kind_at(sp2, 0, 11)
    assert_bx_kind_at(sp2, 2, 0)
    assert_bx_kind_at(sp2, 6, 11)
    assert_bx_kind_at(sp2, 7, 6)
    var st3=copy_state(st2)
    let sp3=bx_next(3,"to \x24{x + `nested \x24{y}`} world`;",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 3, 11)
    assert_bx_kind_at(sp3, 7, 10)
    assert_bx_kind_at(sp3, 9, 6)
    assert_bx_kind_at(sp3, 17, 11)
    assert_bx_kind_at(sp3, 20, 11)
    assert_bx_kind_at(sp3, 21, 6)
    assert_bx_kind_at(sp3, 22, 11)
    assert_bx_kind_at(sp3, 30, 11)
}

// Blood line 875
test "a jsx open tag continues onto the next line" {
    var st1=copy_state(normal())
    let sp1=bx_next(3,"<Button",mut st1)
    assert(st1[0] == 20)
    assert_bx_kind_at(sp1, 0, 11)
    assert_bx_kind_at(sp1, 1, 13)
    var st2=copy_state(st1)
    let sp2=bx_next(3,"  onClick={fn}>",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 2, 14)
    assert_bx_kind_at(sp2, 9, 10)
    assert_bx_kind_at(sp2, 11, 14)
    assert_bx_kind_at(sp2, 14, 11)
}

// Blood line 887
test "javascript arrow functions and block comments keep their kinds" {
    let arrow = bx_one(4, "const add = (a, b) => a + b;")
    assert_bx_kind_at(arrow, 0, 2)
    assert_bx_kind_at(arrow, 6, 0)
    assert_bx_kind_at(arrow, 19, 10)
    assert_bx_kind_at(arrow, 27, 11)
    var st=copy_state(normal())
    let sp=bx_next(4,"/* js",mut st)
    assert(st[0] == 1)
    assert_bx_kind_at(sp, 0, 1)
}

// Blood line 897
test "html tags attributes and entities keep their kinds" {
    var st1=copy_state(normal())
    let sp1=bx_next(15,"<div",mut st1)
    assert(st1[0] == 24)
    assert_bx_kind_at(sp1, 0, 11)
    assert_bx_kind_at(sp1, 1, 13)
    var st2=copy_state(st1)
    let sp2=bx_next(15,"  class=\"foo\">",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 2, 14)
    assert_bx_kind_at(sp2, 7, 10)
    assert_bx_kind_at(sp2, 8, 6)
    assert_bx_kind_at(sp2, 13, 11)
    var st3=copy_state(st2)
    let sp3=bx_next(15,"a &amp; b",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 0)
    assert_bx_kind_at(sp3, 2, 7)
    assert_bx_kind_at(sp3, 6, 7)
    assert_bx_kind_at(sp3, 7, 0)
}

// Blood line 915
test "an html doctype and a multi-line comment tile their lines" {
    let doc = bx_one(15, "<!DOCTYPE html>")
    assert(doc.len() == 1)
    assert_bx_kind_at(doc, 0, 12)
    assert_bx_kind_at(doc, 10, 12)
    var st1=copy_state(normal())
    let sp1=bx_next(15,"<!-- open",mut st1)
    assert(st1[0] == 21)
    assert_bx_kind_at(sp1, 0, 1)
    var st2=copy_state(st1)
    let sp2=bx_next(15,"still",mut st2)
    assert(bx_kind_covers(sp2, 0, 5, 1))
    var st3=copy_state(st2)
    let sp3=bx_next(15,"closed --> <p>hi</p>",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 1)
    assert_bx_kind_at(sp3, 9, 1)
    assert_bx_kind_at(sp3, 12, 13)
}

// Blood line 931
test "xml declarations and CDATA sections keep their kinds" {
    let decl = bx_one(16, "<?xml version=\"1.0\"?>")
    assert_bx_kind_at(decl, 0, 12)
    assert_bx_kind_at(decl, 14, 6)
    assert_bx_kind_at(decl, 20, 12)
    let cdata = bx_one(16, "<![CDATA[ raw ]]>")
    assert_bx_kind_at(cdata, 0, 11)
    assert_bx_kind_at(cdata, 9, 0)
    assert_bx_kind_at(cdata, 14, 11)
    var st1=copy_state(normal())
    let sp1=bx_next(16,"<![CDATA[",mut st1)
    assert(st1[0] == 23)
    assert_bx_kind_at(sp1, 0, 11)
    var st2=copy_state(st1)
    let sp2=bx_next(16,"  raw text",mut st2)
    assert(bx_kind_covers(sp2, 0, 10, 0))
    var st3=copy_state(st2)
    let sp3=bx_next(16,"]]>",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 11)
    let xml_gt = bx_one(16, "<![CDATA[a > b]]>")
    assert(bx_kind_covers(xml_gt, 0, 9, 11))
    assert(bx_kind_covers(xml_gt, 9, 14, 0))
    assert(bx_kind_covers(xml_gt, 14, 17, 11))
}

// Blood line 953
test "html CDATA opens a bogus comment closed by the first angle bracket" {
    assert_bx_whole("<![CDATA[ raw ]]>", bx_one(15, "<![CDATA[ raw ]]>"), 1)
    assert_bx_whole("<![CDATA[>", bx_one(15, "<![CDATA[>"), 1)
    let early = bx_one(15, "<![CDATA[ a > <p>hi</p>")
    assert(bx_kind_covers(early, 0, 13, 1))
    assert_bx_kind_at(early, 13, 0)
    assert_bx_kind_at(early, 14, 11)
    assert_bx_kind_at(early, 15, 13)
    let quoted = bx_one(15, "<![CDATA[\"a>b\" <p>")
    assert(bx_kind_covers(quoted, 0, 12, 1))
    assert_bx_kind_at(quoted, 12, 0)
    assert_bx_kind_at(quoted, 16, 13)
    var st1=copy_state(normal())
    let sp1=bx_next(15,"<![CDATA[ open",mut st1)
    assert(st1[0] == 22)
    assert_bx_whole("<![CDATA[ open", sp1, 1)
    var st2=copy_state(st1)
    let sp2=bx_next(15,"still",mut st2)
    assert(st2[0] == 22)
    assert_bx_whole("still", sp2, 1)
    var st3=copy_state(st2)
    let sp3=bx_next(15,"end > <p>hi</p>",mut st3)
    assert(st3[0] == 0)
    assert(bx_kind_covers(sp3, 0, 5, 1))
    assert_bx_kind_at(sp3, 5, 0)
    assert_bx_kind_at(sp3, 7, 13)
}

// Blood line 977
test "css selectors properties colors at-rules and important keep their kinds" {
    let rule = bx_one(17, ".class { color: #ff00aa; }")
    assert_bx_kind_at(rule, 0, 5)
    assert_bx_kind_at(rule, 9, 14)
    assert_bx_kind_at(rule, 14, 11)
    assert_bx_kind_at(rule, 16, 9)
    assert_bx_kind_at(rule, 23, 11)
    assert_bx_kind_at(rule, 25, 11)
    let media = bx_one(17, "@media (max-width: 600px) {")
    assert_bx_kind_at(media, 0, 12)
    assert_bx_kind_at(media, 7, 11)
    assert_bx_kind_at(media, 8, 14)
    assert_bx_kind_at(media, 17, 12)
    assert_bx_kind_at(media, 19, 8)
    let vars = bx_one(17, "--custom-var: 12px !important;")
    assert_bx_kind_at(vars, 0, 15)
    assert_bx_kind_at(vars, 12, 12)
    assert_bx_kind_at(vars, 14, 8)
    assert_bx_kind_at(vars, 19, 2)
    assert_bx_kind_at(vars, 29, 11)
}

// Blood line 998
test "a css block comment closes and resumes selector lexing" {
    let st = multiline(17,"/* theme"+"\x01"+"colors */ .x { }")
    assert(st[0] == 0)
    var s1=copy_state(normal())
    let p1=bx_next(17,"/* theme",mut s1)
    assert(s1[0] == 1)
    assert_bx_kind_at(p1, 0, 1)
}

// Blood line 1005
test "css hash identifiers with hyphens stay tag tokens inside declaration blocks" {
    var st=copy_state(normal())
    let nested=bx_next(17,".a { #abc-def { color: #abc; } }",mut st)
    assert(st[0] == 0)
    assert(bx_kind_covers(nested, 5, 13, 13))
    assert(bx_kind_covers(nested, 23, 27, 9))
    assert_bx_kind_at(nested, 27, 11)
    let media = bx_one(17, "@media all { #123456-bar { border-color: #abcd; } }")
    assert(bx_kind_covers(media, 13, 24, 13))
    assert(bx_kind_covers(media, 41, 46, 9))
    let trail = bx_one(17, "{ #fff- }")
    assert(bx_kind_covers(trail, 2, 7, 13))
}

// Blood line 1017
test "python triple strings continue across lines for both quote styles" {
    var st1=copy_state(normal())
    let sp1=bx_next(5,"\"\"\"doc",mut st1)
    assert(st1[0] == 7)
    assert(st1[3] == 34)
    assert_bx_kind_at(sp1, 0, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(5,"body text",mut st2)
    assert(bx_kind_covers(sp2, 0, 9, 6))
    var st3=copy_state(st2)
    let sp3=bx_next(5,"\"\"\"",mut st3)
    assert(st3[0] == 0)
    assert_bx_kind_at(sp3, 0, 6)
    assert_bx_whole("'''x'''", bx_one(5, "'''x'''"), 6)
}

// Blood line 1029
test "a backslash protects the quote in raw Python strings in both passes" {
    assert(is_normal(multiline(5,"r\"a\\\"\"\"\"")))
    var state=copy_state(normal())
    let spans=bx_next(5,"r\"a\\\"\" # end",mut state)
    assert(is_normal(state))
    assert_bx_kind_at(spans, 7, 1)
    assert(multiline(5,"r\"\"\"a\\\"\"\"")[0] == 7)
}

// Blood line 1036
test "a python string continues across a trailing backslash" {
    var s1=copy_state(normal())
    let p1=bx_next(5,"msg = \"one \\",mut s1)
    assert(s1[0] == 8)
    assert(s1[3] == 34)
    assert_bx_kind_at(p1, 6, 6)
    assert_bx_kind_at(p1, 11, 7)
    var s2=copy_state(s1)
    let p2=bx_next(5,"two\" + x",mut s2)
    assert(is_normal(s2))
    assert(bx_kind_covers(p2, 0, 4, 6))
    assert_bx_kind_at(p2, 5, 10)
    var r1=copy_state(normal())
    let rp=bx_next(5,"r\"a\\",mut r1)
    assert(r1[0] == 8)
    assert(r1[9] == 1)
    assert_bx_kind_at(rp, 2, 6)
    assert_bx_kind_at(rp, 3, 6)
    assert(is_normal(multiline(5,"x = \"open \\\\")))
    var blank=copy_state(s1)
    let _=bx_next(5,"",mut blank)
    assert(is_normal(blank))
    assert(is_normal(multiline(5,"msg = \"one \\"+"\x01"+""+"\x01"+"x = 1")))
}

// Blood line 1056
test "python raw and f prefixes and decorators keep their contents" {
    let raw = bx_one(5, "r\"C:\\path\"")
    assert_bx_kind_at(raw, 0, 6)
    assert_bx_kind_at(raw, 4, 6)
    let fmt = bx_one(5, "f\"{name}!\"")
    assert_bx_kind_at(fmt, 0, 6)
    assert_bx_kind_at(fmt, 3, 6)
    let deco = bx_one(5, "@app.route(\"/\")")
    assert_bx_kind_at(deco, 0, 12)
    assert_bx_kind_at(deco, 10, 11)
    assert_bx_kind_at(deco, 11, 6)
    assert_bx_whole("# note", bx_one(5, "# note"), 1)
}

// Blood line 1069
test "python keywords definitions and constants keep their kinds" {
    let line = bx_one(5, "async def fetch(x): return None")
    assert_bx_kind_at(line, 0, 2)
    assert_bx_kind_at(line, 6, 2)
    assert_bx_kind_at(line, 10, 5)
    assert_bx_kind_at(line, 20, 3)
    assert_bx_kind_at(line, 27, 9)
    let cls = bx_one(5, "class Row: pass")
    assert_bx_kind_at(cls, 0, 2)
    assert_bx_kind_at(cls, 6, 4)
    assert_bx_kind_at(cls, 11, 2)
}

// Blood line 1081
test "a shell shebang if then and quoted variable keep their kinds" {
    assert_bx_whole("#!/usr/bin/env bash", bx_one(13, "#!/usr/bin/env bash"), 12)
    let branch = bx_one(13, "if [ -f \"\x24FILE\" ]; then")
    assert_bx_kind_at(branch, 0, 3)
    assert_bx_kind_at(branch, 9, 15)
    assert_bx_kind_at(branch, 14, 6)
    assert_bx_kind_at(branch, 19, 3)
}

// Blood line 1089
test "shell dollar quotes close on the same line and resume with their own escape rules" {
    assert(is_normal(multiline(13,"echo \x24'hello'")))
    var state=copy_state(normal())
    let spans=bx_next(13,"echo \x24'it\\'s ok'",mut state)
    assert(is_normal(state))
    assert_bx_kind_at(spans, 5, 6)
    assert_bx_kind_at(spans, 9, 7)
    assert(is_normal(multiline(13,"echo \x24'it"+"\x01"+"\\'s ok'")))
    assert(is_normal(multiline(13,"echo \x24\"hello\\\"\"")))
    assert(is_normal(multiline(13,"echo \x24\"open"+"\x01"+"end\"")))
    assert_bx_kind_at(bx_one(13, "\x24'\x24HOME'"), 2, 6)
    assert_bx_kind_at(bx_one(13, "\x24\"\x24HOME\""), 2, 15)
}

// Blood line 1101
test "a literal shell dollar leaves escaped quotes and backslashes for the quote scanner" {
    assert(is_normal(multiline(13,"echo \x24\"\x24\\\"\"")))
    assert(is_normal(multiline(13,"echo \"\x24\\\"\"")))
    assert(is_normal(multiline(13,"echo \x24\"\x24\\\\\"")))
    assert(is_normal(multiline(13,"echo \"\x24\\\\\"")))
    let spans = bx_one(13, "echo \"\x24\\\"\"")
    assert_bx_kind_at(spans, 6, 6)
    assert(bx_kind_covers(spans, 7, 9, 7))
    assert_bx_kind_at(spans, 9, 6)
}

// Blood line 1111
test "a shell quoted string continues across lines" {
    var st1=copy_state(normal())
    let sp1=bx_next(13,"echo \"hello ",mut st1)
    assert(st1[0] == 9)
    assert_bx_kind_at(sp1, 0, 2)
    assert_bx_kind_at(sp1, 5, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(13,"\x24NAME world\"",mut st2)
    assert(st2[0] == 0)
    assert_bx_kind_at(sp2, 0, 15)
    assert_bx_kind_at(sp2, 5, 6)
    assert_bx_kind_at(sp2, 10, 6)
    var sq1=copy_state(normal())
    let q1=bx_next(13,"'abc",mut sq1)
    assert(sq1[0] == 10)
    assert_bx_kind_at(q1, 0, 6)
    var sq2=copy_state(sq1)
    let q2=bx_next(13,"def'",mut sq2)
    assert(sq2[0] == 0)
    assert_bx_kind_at(q2, 0, 6)
    assert_bx_kind_at(q2, 3, 6)
}

// Blood line 1129
test "shell heredocs match the entire quote-removed word after horizontal space" {
    var listLIT0=StrVec.new()
    listLIT0.push("cat << EOF")
    listLIT0.push("cat <<\t\\EOF")
    listLIT0.push("cat <<E'O'F")
    listLIT0.push("cat <<\"E\"OF # note")
    for ixlistLIT0 in 0..listLIT0.len() {
    let line=listLIT0.get(ixlistLIT0)
    var open=copy_state(normal())
    let _=bx_next(13,line,mut open)
    assert(open[4] == 3)
    var body=copy_state(open)
    let spans=bx_next(13,"EO",mut body)
    assert_bx_whole("EO", spans, 6)
    var done=copy_state(body)
    let end=bx_next(13,"EOF",mut done)
    assert_bx_whole("EOF", end, 13)
    assert(is_normal(done))
    }
    assert(is_normal(multiline(13,"cat <<- \tEOF"+"\x01"+"body"+"\x01"+"\tEOF")))
    assert(is_normal(multiline(13,"cat << E\\ OF"+"\x01"+"body"+"\x01"+"E OF")))
    assert(is_normal(multiline(13,"cat << \"\\EOF\""+"\x01"+"body"+"\x01"+"\\EOF")))
}

// Blood line 1143
test "shell missing words and arithmetic shifts are distinct from empty quoted heredocs" {
    var listLIT0=StrVec.new()
    listLIT0.push("cat <<")
    listLIT0.push("cat <<-  ")
    listLIT0.push("cat << # missing")
    listLIT0.push("((1 << 2))")
    listLIT0.push("((x<<n))")
    listLIT0.push("cat <<< word")
    for ixlistLIT0 in 0..listLIT0.len() {
    let line=listLIT0.get(ixlistLIT0)
    var state=copy_state(normal())
    let _=bx_next(13,line,mut state)
    assert(is_normal(state))
    }
    assert(is_normal(multiline(13,"x=\x24(( (1 + 2)"+"\x01"+" << 2 ))")))
    assert(multiline(13,"cat << 2"+"\x01"+"body")[0] == 12)
    assert(multiline(13,"cat <<''"+"\x01"+"body")[0] == 12)
    assert(is_normal(multiline(13,"cat <<''"+"\x01"+"body"+"\x01"+"")))
    assert(is_normal(multiline(13,"cat <<\"\""+"\x01"+"")))
}

// Blood line 1154
test "shell subshells and nested command substitutions keep redirects and arithmetic separate" {
    var listLIT0=StrVec.new()
    listLIT0.push("((cd dir && make) || cat <<'EOF'")
    listLIT0.push("msg=\x24(cat <<'EOF'")
    for ixlistLIT0 in 0..listLIT0.len() {
    let start=listLIT0.get(ixlistLIT0)
    var opened=copy_state(normal())
    let _=bx_next(13,start,mut opened)
    var body=copy_state(opened)
    let spans=bx_next(13,"it's literal",mut body)
    assert(body[0] == 12)
    assert_bx_whole("it's literal", spans, 6)
    var closed=copy_state(body)
    let _=bx_next(13,"EOF",mut closed)
    var done=copy_state(closed)
    let _=bx_next(13,")",mut done)
    assert(is_normal(done))
    }
    assert(multiline(13,"((cd dir && make) ||"+"\x01"+"cat <<'EOF'"+"\x01"+"body")[0] == 12)
    assert(multiline(13,"((cat <<'EOF'"+"\x01"+"it's literal")[0] == 12)
    assert(is_normal(multiline(13,"((x << 2))")))
    assert(is_normal(multiline(13,"x=\x24(printf '%d\\n' \x24(("+"\x01"+"1 << 2"+"\x01"+")))")))
    assert(is_normal(multiline(13,"x=\x24(( 1 + \x24(echo \")\") ))")))
    assert(is_normal(multiline(13,"x=\"\x24(cat <<EOF"+"\x01"+"it's literal"+"\x01"+"EOF"+"\x01"+")\"")))
}

// Blood line 1171
test "shell heredocs swallow their body until the delimiter" {
    var h1=copy_state(normal())
    let p1=bx_next(13,"cat <<EOF",mut h1)
    assert(h1[2] == 1)
    assert(h1[4] == 3)
    assert_bx_kind_at(p1, 0, 5)
    assert_bx_kind_at(p1, 4, 10)
    var h2=copy_state(h1)
    let p2=bx_next(13,"line one",mut h2)
    assert(h2[0] == 12)
    assert(bx_kind_covers(p2, 0, 8, 6))
    var h3=copy_state(h2)
    let p3=bx_next(13,"EOF",mut h3)
    assert(is_normal(h3))
    assert_bx_whole("EOF", p3, 13)
    var t1=copy_state(normal())
    let r1=bx_next(13,"cat <<-EOF",mut t1)
    assert(t1[3] == 1)
    assert(t1[4] == 3)
    assert_bx_kind_at(r1, 4, 10)
    var t2=copy_state(t1)
    let r2=bx_next(13,"\tinside",mut t2)
    assert(bx_kind_covers(r2, 0, 7, 6))
    var t3=copy_state(t2)
    let r3=bx_next(13,"\tEOF",mut t3)
    assert(is_normal(t3))
    assert_bx_kind_at(r3, 0, 0)
    assert_bx_kind_at(r3, 3, 13)
}

// Blood line 1194
test "sql keywords parameters and null keep their kinds" {
    let line = bx_one(14, "select id, name FROM users WHERE id = 1;")
    assert_bx_kind_at(line, 0, 2)
    assert_bx_kind_at(line, 16, 2)
    assert_bx_kind_at(line, 27, 2)
    assert_bx_kind_at(line, 33, 0)
    assert_bx_kind_at(line, 38, 8)
    let nulls = bx_one(14, "SELECT NULL")
    assert_bx_kind_at(nulls, 0, 2)
    assert_bx_kind_at(nulls, 7, 9)
    let params = bx_one(14, "SELECT * FROM t WHERE id = :id AND name = ?;")
    assert_bx_kind_at(params, 27, 15)
    assert_bx_kind_at(params, 42, 15)
}

// Blood line 1208
test "sql block comments and single-quoted strings carry across lines" {
    assert(is_normal(multiline(14,"/* head"+"\x01"+"body"+"\x01"+"tail */ SELECT 1;")))
    var q1=copy_state(normal())
    let p1=bx_next(14,"INSERT INTO t VALUES ('it''s ",mut q1)
    assert(q1[0] == 13)
    assert_bx_kind_at(p1, 21, 11)
    assert_bx_kind_at(p1, 22, 6)
    var q2=copy_state(q1)
    let p2=bx_next(14,"fine');",mut q2)
    assert(q2[0] == 0)
    assert_bx_kind_at(p2, 0, 6)
    assert_bx_kind_at(p2, 4, 6)
    assert_bx_kind_at(p2, 5, 11)
}

// Blood line 1220
test "a sql e-string protects a backslash-escaped quote and a backslash" {
    var estate=copy_state(normal())
    let espans=bx_next(14,"SELECT E'\\'' AS c",mut estate)
    assert(is_normal(estate))
    assert_bx_kind_at(espans, 8, 6)
    assert_bx_kind_at(espans, 9, 7)
    assert_bx_kind_at(espans, 11, 6)
    assert_bx_kind_at(espans, 13, 2)
    var lstate=copy_state(normal())
    let lspans=bx_next(14,"SELECT e'a\\\\b' c",mut lstate)
    assert(is_normal(lstate))
    assert_bx_kind_at(lspans, 10, 7)
    assert_bx_kind_at(lspans, 13, 6)
    assert_bx_kind_at(lspans, 14, 0)
    var open=copy_state(normal())
    let _=bx_next(14,"SELECT E'a\\",mut open)
    assert(open[0] == 13 && open[3] == 1)
    var closed=copy_state(open)
    let _=bx_next(14,"b';",mut closed)
    assert(is_normal(closed))
    var plain=copy_state(normal())
    let pspans=bx_next(14,"SELECT 'a\\' b",mut plain)
    assert(is_normal(plain))
    assert_bx_kind_at(pspans, 9, 6)
    var escaped=copy_state(normal())
    let _=bx_next(14,"SELECT E'a\\' b",mut escaped)
    assert(escaped[0] == 13)
}

// Blood line 1242
test "sql dollar quotes swallow every line until the matching tag" {
    var d1=copy_state(normal())
    let p1=bx_next(14,"CREATE FUNCTION f() RETURNS int AS \x24\x24",mut d1)
    assert(d1[0] == 14)
    assert_bx_kind_at(p1, 0, 2)
    assert_bx_kind_at(p1, 28, 4)
    assert_bx_kind_at(p1, 35, 6)
    var d2=copy_state(d1)
    let p2=bx_next(14,"SELECT 'x';",mut d2)
    assert(d2[0] == 14)
    assert(bx_kind_covers(p2, 0, 11, 6))
    var d3=copy_state(d2)
    let p3=bx_next(14,"\x24\x24 LANGUAGE sql;",mut d3)
    assert(is_normal(d3))
    assert_bx_kind_at(p3, 0, 6)
    assert_bx_kind_at(p3, 3, 0)
}

// Blood line 1256
test "Makefile definitions and continuations carry the same state through skipped lines" {
    assert(is_normal(multiline(20,"define MSG"+"\x01"+"hello \\"+"\x01"+"endef")))
    assert(is_normal(multiline(20,"OBJ := foo.o \\"+"\x01"+"  bar.o \\"+"\x01"+"  baz.o")))
    assert(multiline(20,"all: foo.o \\")[0] == 16)
    assert(multiline(20,"undefine FOO \\")[0] == 16)
    assert(multiline(20,"\x24(MACRO) \\")[0] == 16)
    assert(is_normal(multiline(20,"OBJ := a \\"+"\x01"+"")))
    assert(is_normal(multiline(20,"OBJ := a \\ ")))
    assert(is_normal(multiline(20,"OBJ := a \\\\")))
    let recipe = multiline(20,"\techo \\"+"\x01"+"  # comment \\")
    assert(recipe[0] == 17)
    var done=copy_state(recipe)
    let spans=bx_next(20,"define MSG",mut done)
    assert_bx_kind_at(spans, 0, 5)
    assert(is_normal(done))
    assert(is_normal(multiline(20,"\techo \\"+"\x01"+"")))
}

// Blood line 1272
test "makefile targets assignments and conditionals keep their kinds" {
    let rule = bx_one(20, "all: main.o util.o")
    assert_bx_kind_at(rule, 0, 5)
    assert_bx_kind_at(rule, 3, 10)
    assert_bx_kind_at(rule, 5, 0)
    let assign = bx_one(20, "CC := clang")
    assert_bx_kind_at(assign, 0, 15)
    assert_bx_kind_at(assign, 3, 10)
    assert_bx_kind_at(assign, 6, 0)
    let cond = bx_one(20, "ifeq (\x24(OS),Linux)")
    assert_bx_kind_at(cond, 0, 3)
    assert_bx_kind_at(cond, 6, 15)
    assert_bx_kind_at(cond, 12, 0)
    assert_bx_whole("# note", bx_one(20, "# note"), 1)
}

// Blood line 1287
test "a makefile recipe line highlights its variable references" {
    let recipe = bx_one(20, "\t\x24(CC) \x24@ \x24<")
    assert_bx_kind_at(recipe, 0, 0)
    assert_bx_kind_at(recipe, 1, 15)
    assert_bx_kind_at(recipe, 5, 15)
    assert_bx_kind_at(recipe, 7, 15)
    assert_bx_kind_at(recipe, 10, 15)
}

// Blood line 1295
test "a dockerfile from run copy flag and env variable keep their kinds" {
    let origin = bx_one(18, "FROM rust:1.80 AS builder")
    assert_bx_kind_at(origin, 0, 2)
    assert_bx_kind_at(origin, 5, 0)
    assert_bx_kind_at(origin, 10, 8)
    let run = bx_one(18, "RUN apt-get update && echo done")
    assert_bx_kind_at(run, 0, 2)
    assert_bx_kind_at(run, 19, 10)
    assert_bx_kind_at(run, 22, 0)
    let copied = bx_one(18, "COPY --from=builder /app /app")
    assert_bx_kind_at(copied, 0, 2)
    assert_bx_kind_at(copied, 5, 14)
    assert_bx_kind_at(copied, 18, 14)
    let env = bx_one(18, "ENV PATH=\x24PATH:/usr/bin")
    assert_bx_kind_at(env, 0, 2)
    assert_bx_kind_at(env, 9, 15)
    assert_bx_kind_at(env, 13, 15)
    assert_bx_whole("# note", bx_one(18, "# note"), 1)
}

// Blood line 1314
test "every diff line shape maps to one whole-line span" {
    assert_bx_whole("diff --git a/x b/x", bx_one(19, "diff --git a/x b/x"), 13)
    assert_bx_whole("--- a/x", bx_one(19, "--- a/x"), 13)
    assert_bx_whole("+++ b/x", bx_one(19, "+++ b/x"), 13)
    assert_bx_whole("@@ -1,3 +1,4 @@", bx_one(19, "@@ -1,3 +1,4 @@"), 18)
    assert_bx_whole("+added", bx_one(19, "+added"), 16)
    assert_bx_whole("-removed", bx_one(19, "-removed"), 17)
    assert_bx_whole(" context", bx_one(19, " context"), 0)
}

// Blood line 1323
test "ini sections properties values and comments keep their kinds" {
    assert_bx_whole("[section]", bx_one(23, "[section]"), 13)
    let kv = bx_one(23, "key = value")
    assert_bx_kind_at(kv, 0, 14)
    assert_bx_kind_at(kv, 4, 10)
    assert_bx_kind_at(kv, 6, 0)
    let num = bx_one(23, "name = 42")
    assert_bx_kind_at(num, 7, 8)
    let yes = bx_one(23, "enabled = true")
    assert_bx_kind_at(yes, 10, 9)
    assert_bx_whole("# note", bx_one(23, "# note"), 1)
    assert_bx_whole("; note", bx_one(23, "; note"), 1)
}

// Blood line 1336
test "json keys values numbers and constants keep their kinds" {
    let obj = bx_one(9, "{\"key\": \"value\", \"n\": -1.5e+3}")
    assert_bx_kind_at(obj, 0, 11)
    assert_bx_kind_at(obj, 1, 14)
    assert_bx_kind_at(obj, 8, 6)
    assert_bx_kind_at(obj, 22, 8)
    assert_bx_kind_at(obj, 29, 11)
    let arr = bx_one(9, "[true, false, null]")
    assert_bx_kind_at(arr, 1, 9)
    assert_bx_kind_at(arr, 7, 9)
    assert_bx_kind_at(arr, 14, 9)
}

// Blood line 1348
test "json string escapes are their own escape spans" {
    let obj = bx_one(9, "{\"s\": \"a\\nb\"}")
    assert_bx_kind_at(obj, 0, 11)
    assert_bx_kind_at(obj, 8, 7)
    assert_bx_kind_at(obj, 9, 7)
    assert_bx_kind_at(obj, 10, 6)
}

// Blood line 1355
test "yaml keys scalars numbers booleans and anchors keep their kinds" {
    let kv = bx_one(10, "key: value")
    assert_bx_kind_at(kv, 0, 14)
    assert_bx_kind_at(kv, 3, 11)
    assert_bx_kind_at(kv, 5, 0)
    assert_bx_whole("---", bx_one(10, "---"), 13)
    let yes = bx_one(10, "enabled: true")
    assert_bx_kind_at(yes, 9, 9)
    let num = bx_one(10, "count: 42")
    assert_bx_kind_at(num, 7, 8)
    let anchor = bx_one(10, "base: &anchor")
    assert_bx_kind_at(anchor, 6, 15)
    assert_bx_kind_at(anchor, 12, 15)
    assert_bx_whole("# note", bx_one(10, "# note"), 1)
}

// Blood line 1370
test "YAML block headers require a value position and at most one sign and indent" {
    var listLIT0=StrVec.new()
    listLIT0.push("run: echo hi |")
    listLIT0.push("url: a >")
    listLIT0.push("- echo | # pipe")
    listLIT0.push("x: |0")
    listLIT0.push("x: >12")
    listLIT0.push("x: |+-")
    listLIT0.push("x: >2+2")
    for ixlistLIT0 in 0..listLIT0.len() {
    let line=listLIT0.get(ixlistLIT0)
    var state=copy_state(normal())
    let _=bx_next(10,line,mut state)
    assert(is_normal(state))
    }
    var listLIT7=StrVec.new()
    listLIT7.push("run: |-2 # literal")
    listLIT7.push("- >9+\t# folded")
    listLIT7.push("|")
    listLIT7.push("key: &body >-")
    listLIT7.push("run: &default-script |")
    listLIT7.push("- - |")
    listLIT7.push("--- - |")
    listLIT7.push("? |")
    for ixlistLIT7 in 0..listLIT7.len() {
    let line=listLIT7.get(ixlistLIT7)
    var state=copy_state(normal())
    let _=bx_next(10,line,mut state)
    assert(state[0] == 6)
    }
}

// Blood line 1380
test "YAML anchors and aliases include dashes and dots up to a flow boundary" {
    var state=copy_state(normal())
    let anchor=bx_next(10,"&default-script |",mut state)
    assert(state[0] == 6)
    assert(bx_kind_covers(anchor, 0, 15, 15))
    let alias = bx_one(10, "[*default.anchor, x]")
    assert(bx_kind_covers(alias, 1, 16, 15))
    assert_bx_kind_at(alias, 16, 11)
    assert(multiline(10,"- - |"+"\x01"+"    body")[0] == 6)
}

// Blood line 1389
test "a yaml block scalar swallows its indented lines" {
    var st1=copy_state(normal())
    let sp1=bx_next(10,"text: |",mut st1)
    assert(st1[0] == 6)
    assert(st1[3] == 124)
    assert(st1[2] == 0)
    assert_bx_kind_at(sp1, 0, 14)
    assert_bx_kind_at(sp1, 6, 11)
    var st2=copy_state(st1)
    let sp2=bx_next(10,"  line one",mut st2)
    assert(st2[0] == 6)
    assert(bx_kind_covers(sp2, 0, 10, 6))
    var st3=copy_state(st2)
    let sp3=bx_next(10,"next: 1",mut st3)
    assert(is_normal(st3))
    assert_bx_kind_at(sp3, 0, 14)
}

// Blood line 1403
test "toml tables properties numbers and booleans keep their kinds" {
    assert_bx_whole("[package]", bx_one(11, "[package]"), 13)
    assert_bx_whole("[[bin]]", bx_one(11, "[[bin]]"), 13)
    let kv = bx_one(11, "name = \"bbat\"")
    assert_bx_kind_at(kv, 0, 14)
    assert_bx_kind_at(kv, 5, 10)
    assert_bx_kind_at(kv, 7, 6)
    let edition = bx_one(11, "edition = 2021")
    assert_bx_kind_at(edition, 10, 8)
    let debug = bx_one(11, "debug = true")
    assert_bx_kind_at(debug, 8, 9)
    let when = bx_one(11, "when = 1979-05-27")
    assert_bx_kind_at(when, 7, 8)
}

// Blood line 1423
test "TOML only counts unescaped quotes toward a multiline basic string close" {
    let open = multiline(11,"a = \"\"\"a\\\"\"\""+"\x01"+"b\\\"\"\"")
    assert(open[0] == 7)
    var listLIT2=StrVec.new()
    listLIT2.push("\\\\\"\"\"")
    listLIT2.push("\"\"\"\"")
    listLIT2.push("\"\"\"\"\"")
    for ixlistLIT2 in 0..listLIT2.len() {
    let tail=listLIT2.get(ixlistLIT2)
    var done=copy_state(open)
    let spans=bx_next(11,""+tail+" # ok",mut done)
    assert(is_normal(done))
    assert_bx_kind_at(spans, str.len(tail) + 1, 1)
    }
    assert(is_normal(multiline(11,"a = '''one"+"\x01"+"\\'''")))
}

// Blood line 1433
test "toml triple-quoted strings continue across lines for both quote styles" {
    var st1=copy_state(normal())
    let sp1=bx_next(11,"desc = \"\"\"first",mut st1)
    assert(st1[0] == 7)
    assert_bx_kind_at(sp1, 0, 14)
    assert_bx_kind_at(sp1, 7, 6)
    var st2=copy_state(st1)
    let sp2=bx_next(11,"second",mut st2)
    assert(bx_kind_covers(sp2, 0, 6, 6))
    var st3=copy_state(st2)
    let sp3=bx_next(11,"third\"\"\"",mut st3)
    assert(is_normal(st3))
    assert_bx_kind_at(sp3, 5, 6)
    let literal = bx_one(11, "lit = '''text'''")
    assert_bx_kind_at(literal, 6, 6)
    assert_bx_kind_at(literal, 13, 6)
}

// Blood line 1447
test "markdown headings inline code bold links and rules keep their kinds" {
    assert_bx_whole("# Heading", bx_one(12, "# Heading"), 19)
    assert_bx_whole("`code`", bx_one(12, "`code`"), 20)
    let bold = bx_one(12, "**bold**")
    assert_bx_kind_at(bold, 0, 2)
    assert_bx_kind_at(bold, 7, 2)
    let link = bx_one(12, "[link](url)")
    assert_bx_kind_at(link, 0, 20)
    assert_bx_kind_at(link, 10, 20)
    assert_bx_whole("---", bx_one(12, "---"), 11)
    assert_bx_whole("> quoted", bx_one(12, "> quoted"), 1)
}

// Blood line 1459
test "a line of unclosed markdown brackets reaches end of line once" {
    let opens = str.repeat("[", 40000)
    assert_bx_whole(opens, bx_one(12, opens), 0)
    let images = str.repeat("![", 40000)
    assert_bx_whole(images, bx_one(12, images), 0)
    let mixed = bx_one(12, "[a] [b](c) [d]")
    assert_bx_kind_at(mixed, 1, 0)
    assert_bx_kind_at(mixed, 5, 20)
    assert_bx_kind_at(mixed, 12, 0)
}

// Blood line 1469
test "unclosed markdown inline link paren stays plain and scans linearly" {
    assert_bx_whole("[text](url", bx_one(12, "[text](url"), 0)
    assert_bx_whole("![alt](url", bx_one(12, "![alt](url"), 0)
    assert_bx_whole("[a](", bx_one(12, "[a]("), 0)
    let after = bx_one(12, "[a](b) [c](d")
    assert_bx_kind_at(after, 0, 20)
    assert_bx_kind_at(after, 5, 20)
    assert_bx_kind_at(after, 7, 0)
    assert_bx_kind_at(after, 11, 0)
    let styled = bx_one(12, "[a](**bold**")
    assert_bx_kind_at(styled, 0, 0)
    assert_bx_kind_at(styled, 6, 2)
    let many_open = str.repeat("[",40000)+"]("+str.repeat("a",40000)
    assert_bx_whole(many_open, bx_one(12, many_open), 0)
}

// Blood line 1484
test "Markdown rejects backticks in backtick fence info only" {
    var state=copy_state(normal())
    let spans=bx_next(12,"```code```",mut state)
    assert(is_normal(state))
    assert_bx_whole("```code```", spans, 20)
    assert(is_normal(multiline(12,"  ```js `info")))
    assert(multiline(12,"~~~js `info")[13] != 0)
}

// Blood line 1491
test "a rust fence inside markdown dispatches to the rust lexer" {
    let st = multiline(12,"```rust"+"\x01"+"fn main() {}"+"\x01"+"```")
    assert(is_normal(st))
    var st1=copy_state(normal())
    let sp1=bx_next(12,"```rust",mut st1)
    assert(st1[13] == (1*16777216+96*65536+3))
    assert_bx_kind_at(sp1, 0, 1)
    var st2=copy_state(st1)
    let sp2=bx_next(12,"fn main() {}",mut st2)
    assert_bx_kind_at(sp2, 0, 2)
    assert_bx_kind_at(sp2, 3, 5)
    var st3=copy_state(st2)
    let sp3=bx_next(12,"```",mut st3)
    assert(is_normal(st3))
    assert_bx_kind_at(sp3, 0, 1)
}

// Blood line 1504
test "a python tilde fence dispatches to the python lexer" {
    var st1=copy_state(normal())
    let sp1=bx_next(12,"~~~py",mut st1)
    assert(st1[13] == (5*16777216+126*65536+3))
    assert_bx_kind_at(sp1, 0, 1)
    var st2=copy_state(st1)
    let sp2=bx_next(12,"def f():",mut st2)
    assert_bx_kind_at(sp2, 0, 2)
    assert_bx_kind_at(sp2, 4, 5)
    var st3=copy_state(st2)
    let sp3=bx_next(12,"~~~",mut st3)
    assert(is_normal(st3))
    assert_bx_kind_at(sp3, 0, 1)
}

// Blood line 1515
test "range skipping inside a Markdown fence preserves the embedded lexer" {
    let open = multiline(12,"```rs"+"\x01"+"/* outer"+"\x01"+"/* inner */")
    assert(open[0] == 1)
    var st=copy_state(open)
    let tokens=bx_next(12,"end */ fn f() {}",mut st)
    assert_bx_kind_at(tokens, 0, 1)
    assert_bx_kind_at(tokens, 7, 2)
    assert(st[0] == 0)
    var closed=copy_state(st)
    let _=bx_next(12,"```",mut closed)
    assert(is_normal(closed))
    let shell = multiline(12,"~~~console"+"\x01"+"cat <<EOF"+"\x01"+"body")
    assert(shell[0] == 12)
    var unusedState=copy_state(shell)
    let delimiter=bx_next(12,"EOF",mut unusedState)
    assert_bx_whole("EOF", delimiter, 13)
}

// Blood line 1529
test "markdown an inline code span closes on a backtick run of its own width" {
    assert_bx_whole("`x`", bx_one(12, "`x`"), 20)
    let inline = bx_one(12, "Some `code` here.")
    assert(inline.len() == 3)
    assert_bx_kind_at(inline, 0, 0)
    assert_bx_kind_at(inline, 5, 20)
    assert_bx_kind_at(inline, 10, 20)
    assert_bx_kind_at(inline, 11, 0)
    let two = bx_one(12, "`a` b `c`")
    assert(two.len() == 3)
    assert_bx_kind_at(two, 0, 20)
    assert_bx_kind_at(two, 3, 0)
    assert_bx_kind_at(two, 6, 20)
    assert(span_kind_at(two, 9) == -1)
}

// Blood line 1544
test "markdown inline code skips longer runs and fences require fewer than four spaces" {
    let spans = bx_one(12, "`a `` b` tail")
    assert(bx_kind_covers(spans, 0, 8, 20))
    assert_bx_kind_at(spans, 8, 0)
    let longer = bx_one(12, "`a ``` b` tail")
    assert(bx_kind_covers(longer, 0, 9, 20))
    assert_bx_kind_at(longer, 9, 0)
    assert(is_normal(multiline(12,"    ```")))
    assert(is_normal(multiline(12,"\t~~~")))
    assert(multiline(12,"   ```"+"\x01"+"    ```")[13] != 0)
}

// Blood line 1555
test "markdown a double-backtick span swallows the single ticks inside it" {
    let wide = bx_one(12, "``double `ticks` ``")
    assert(wide.len() == 1)
    assert(bx_kind_covers(wide, 0, 19, 20))
}

// Blood line 1560
test "markdown an unmatched backtick run runs to the end of its line" {
    assert_bx_whole("`lone", bx_one(12, "`lone"), 20)
    let trailing = bx_one(12, "a `b` `c")
    assert(trailing.len() == 4)
    assert_bx_kind_at(trailing, 0, 0)
    assert_bx_kind_at(trailing, 2, 20)
    assert_bx_kind_at(trailing, 5, 0)
    assert_bx_kind_at(trailing, 6, 20)
}

// Blood line 1582
test "utf-8 bytes inside strings comments and identifiers stay whole" {
    let text = bx_one(1, "let s = \"héllo\";")
    assert_bx_kind_at(text, 8, 6)
    assert_bx_kind_at(text, 11, 6)
    assert_bx_kind_at(text, 14, 6)
    let comment = bx_one(1, "// héllo")
    assert_bx_kind_at(comment, 4, 1)
    assert_bx_kind_at(comment, 5, 1)
    let ident = bx_one(1, "let café = 1;")
    assert_bx_kind_at(ident, 4, 0)
    assert_bx_kind_at(ident, 7, 0)
    assert_bx_kind_at(ident, 8, 0)
}

// Blood line 1595
test "unterminated constructs leave their multi-line state open" {
    var cst=copy_state(normal())
    let csp=bx_next(7,"\"open\\",mut cst)
    assert(cst[0] == 5)
    assert_bx_kind_at(csp, 5, 7)
    var rst=copy_state(normal())
    let rsp=bx_next(1,"/* open",mut rst)
    assert(rst[0] == 1)
    assert(rst[2] == 1)
    assert_bx_kind_at(rsp, 0, 1)
    var pst=copy_state(normal())
    let psp=bx_next(5,"\"\"\"open",mut pst)
    assert(pst[0] == 7)
    assert(pst[3] == 34)
    assert_bx_kind_at(psp, 0, 6)
    var sst=copy_state(normal())
    let ssp=bx_next(14,"\x24\x24open",mut sst)
    assert(sst[0] == 14)
    assert_bx_kind_at(ssp, 0, 6)
    var jst=copy_state(normal())
    let jsp=bx_next(4,"`open",mut jst)
    assert(jst[0] == 18)
    assert_bx_kind_at(jsp, 0, 6)
    var hst=copy_state(normal())
    let hsp=bx_next(15,"<div",mut hst)
    assert(hst[0] == 24)
    assert_bx_kind_at(hsp, 1, 13)
}

// Blood line 1617
test "ini signed numbers terminate and highlight as Number" {
    let neg = bx_one(23, "PORT=-1")
    assert(bx_kind_covers(neg, 0, 4, 14))
    assert_bx_kind_at(neg, 4, 10)
    assert(bx_kind_covers(neg, 5, 7, 8))
    let pos = bx_one(23, "OFFSET=+42")
    assert(bx_kind_covers(pos, 0, 6, 14))
    assert_bx_kind_at(pos, 6, 10)
    assert(bx_kind_covers(pos, 7, 10, 8))
    let flt = bx_one(23, "TEMP=-3.14e-2")
    assert(bx_kind_covers(flt, 5, 13, 8))
    let hex = bx_one(23, "MASK=-0xFF")
    assert(bx_kind_covers(hex, 5, 10, 8))
    let word = bx_one(23, "FLAG=-alpha")
    assert(bx_kind_covers(word, 0, 4, 14))
    assert_bx_kind_at(word, 4, 10)
    assert_bx_kind_at(word, 6, 0)
}

// Blood line 1635
test "rust raw identifiers match blood while keeping raw strings intact" {
    assert_bx_whole("r#type", bx_one(1, "r#type"), 0)
    assert_bx_whole("r#match", bx_one(1, "r#match"), 0)
    assert_bx_whole("r#_", bx_one(1, "r#_"), 0)
    assert_bx_whole("r#Type", bx_one(1, "r#Type"), 4)
    assert(bx_kind_covers(bx_one(1, "r#fn()"), 0, 4, 5))
    assert_bx_whole("r#\"hi\"#", bx_one(1, "r#\"hi\"#"), 6)
    assert_bx_whole("r##\"hi\"##", bx_one(1, "r##\"hi\"##"), 6)
    assert_bx_whole("r#type", bx_one(2, "r#type"), 0)
    let c_sp = bx_one(7, "r#type")
    assert(c_sp.len() > 1 && span_kind_at(c_sp, 0) == 0)
}

// Blood line 1669
test "python raw single-line strings emit StringLit for escapes, preserve quote protection, and keep raw across continuations" {
    assert_bx_whole("r\"\\n\"", bx_one(5, "r\"\\n\""), 6)
    assert_bx_whole("r'\\''", bx_one(5, "r'\\''"), 6)
    assert_bx_whole("r'\\\\'", bx_one(5, "r'\\\\'"), 6)
    assert_bx_whole("r\"a\\\"\"", bx_one(5, "r\"a\\\"\""), 6)
    assert_bx_whole("rf\"\\d+\"", bx_one(5, "rf\"\\d+\""), 6)
    assert_bx_whole("R'\\t'", bx_one(5, "R'\\t'"), 6)
    assert_bx_whole("r\"\\\" + x", bx_one(5, "r\"\\\" + x"), 6)
    let after_q = bx_one(5, "r'\\'' # ok")
    assert(bx_kind_covers(after_q, 0, 5, 6))
    assert_bx_kind_at(after_q, 6, 1)
    var r1=copy_state(normal())
    let p1=bx_next(5,"r\"a\\",mut r1)
    assert(r1[0] == 8 && r1[3] == 34 && r1[9] == 1)
    assert_bx_whole("r\"a\\", p1, 6)
    var r2=copy_state(r1)
    let p2=bx_next(5,"b\\n\\",mut r2)
    assert(r2[0] == 8 && r2[9] == 1)
    assert_bx_whole("b\\n\\", p2, 6)
    var r3=copy_state(r2)
    let p3=bx_next(5,"c\\t\" + x",mut r3)
    assert(is_normal(r3))
    assert(bx_kind_covers(p3, 0, 4, 6))
    assert_bx_kind_at(p3, 5, 10)
    assert(is_normal(multiline(5,"r\"a\\"+"\x01"+"b\\n\\"+"\x01"+"c\\t\" + x")))
    var n1=copy_state(normal())
    let _=bx_next(5,"\"a\\",mut n1)
    assert(n1[0] == 8 && n1[9] == 0)
    var n2=copy_state(n1)
    let np2=bx_next(5,"b\\n\"",mut n2)
    assert(is_normal(n2))
    assert_bx_kind_at(np2, 1, 7)
}
