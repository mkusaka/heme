// Public-behaviour ports of pkg/toml/toml_tests, rules_tests and edit_fmt_tests.
use std.str
use core
use doc
use path
use json
use cli
use edit
use quoted
use cst
use testkit.{offset,shown,query,change,layout,format}
fn ok(s: str) -> bool { offset(Bytes.from_str(s),false) < 0 }
fn location(s: str) -> str {
    var p = core.init(Bytes.from_str(s),false); doc.parse(mut p)
    core.location(p.b,p.err,false)+":"+str.from_i64(p.err)
}
test "CRLF errors report raw offsets and scalar columns" {
    assert(location("a=1\r\nb = ?") == "2:5:9")
    assert(location("\"é🦊\" = ?") == "1:8:11")
}
test "typed scalar accessors via value tags" {
    let s = "s='hi'\ni=42\nb=true\nf=3.5\nd=2024-02-29\narr=[1,2]\n[tbl]\nk='v'"
    var p = core.init(Bytes.from_str(s),false); doc.parse(mut p)
    assert(p.nodes[path.select(p,"s")] == 6)
    assert(p.nodes[path.select(p,"i")] == 8)
    assert(p.nodes[path.select(p,"b")] == 7)
    assert(p.nodes[path.select(p,"f")] == 9)
    assert(p.nodes[path.select(p,"d")] == 11)
    assert(p.nodes[path.select(p,"arr")+9] == 2)
    assert(path.select(p,"missing") == -1)
}
test "booleans are lowercase and exact" {
    assert(shown("a=true\nb=false") == "{\"a\":true,\"b\":false}")
    let bad = str.split("True TRUE FAlse truee f false0"," ")
    for i in 0..bad.len() { assert(!ok("a="+bad.get(i))) }
}
test "basic and literal strings and Unicode scalar bounds" {
    assert(shown("x='\\n'\ny=\"\\u00E9\\U0001F600\"") == "{\"x\":\"\\\\n\",\"y\":\"é😀\"}")
    assert(!ok("a=\"\\uDFFF\"") && !ok("a=\"\\U00110000\""))
}
test "multiline first newline, folding and trailing quotes" {
    assert(shown("a='''\r\nx''''' ") == "{\"a\":\"x''\"}")
    assert(shown("a=\"\"\"\nhello \\ \r\n  world\"\"\"") == "{\"a\":\"hello world\"}")
    assert(!ok("a='''x''''''"))
}
test "control characters in strings and comments" {
    for c in 0..128 {
        if c == 9 || c == 10 || (c >= 32 && c < 127) { continue }
        var b = Bytes.from_str("a='x"); b.push(c); b.push(39)
        assert(offset(b,false) == 4)
        var comment = Bytes.from_str("# x"); comment.push(c)
        assert(offset(comment,false) == 3)
    }
}
test "bare, quoted, empty and dotted keys" {
    assert(shown("\"\".\"\" = 1") == "{\"\":{\"\":1}}")
    assert(shown("[[\"\"]]\n\"\" = 1") == "{\"\":[{\"\":1}]}")
    assert(ok("001=1\n- = 2\n_=3\n'日本語'=4"))
    assert(!ok("日本語=4"))
}
test "dotted keys in nested tables cannot bypass depth bound" {
    assert(!ok("["+str.repeat("a.",64)+"a]"))
    assert(!ok("a={"+str.repeat("x.",64)+"y=1}"))
    assert(ok("["+str.repeat("a.",63)+"a]"))
}
test "a NUL-escaped key is distinct from a nested key" {
    let text = "\"a\\u0000b\"=1\na.b=2\n'\\u0000'=3"
    assert(query(text,"\"a\\u0000b\"",false,false) == "1")
    assert(query(text,"a.b",false,false) == "2")
    assert(query(text,"'\\u0000'",false,false) == "3")
}
test "malformed UTF-8 and truncated sequences" {
    var b = Bytes.from_str("# "); b.push(255); assert(offset(b,false) == 2)
    var over = Bytes.new(); over.push(224); over.push(128); over.push(128); assert(offset(over,false) == 1)
    var surrogate = Bytes.new(); surrogate.push(237); surrogate.push(160); surrogate.push(128); assert(offset(surrogate,false) == 1)
    var partial = Bytes.new(); partial.push(240); partial.push(159); partial.push(152); assert(offset(partial,false) == 3)
}
test "encode_json_into appends, preserving order and DEL" {
    var p = core.init(Bytes.from_str("z=1\na=\"\\u007f\"\nm=3"),false); doc.parse(mut p)
    var b = Bytes.from_str("prefix:"); json.encode_json_into(p,0,false,mut b)
    assert(b.to_str() == "prefix:{\"z\":1,\"a\":\""+str.from_byte(127)+"\",\"m\":3}")
}
test "control bytes at every scan boundary" {
    for i in 0..68 {
        let pad = str.repeat("x",i)
        assert(offset(Bytes.from_str("a='"+pad+str.from_byte(31)+"'"),false) == 3+i)
        assert(offset(Bytes.from_str("#"+pad+str.from_byte(127)),false) == 1+i)
    }
}
test "non-ASCII including C1 is preserved, DEL refused" {
    let s = str.repeat("é\u{80}日",32)
    assert(ok("a='"+s+"'"))
    assert(!ok("a='"+s+str.from_byte(127)+"'"))
}
test "decoded key conflicts and field starts" {
    assert(location("a = 1\r\n   \"\\u0061\" = [\r\n  1, 2\r\n]") == "2:4:10")
    assert(location("[app.http]\n[app.http]") == "2:6:16")
    assert(location("x={a.b=1, a.'b'=[\n2]}") == "1:13:12")
    assert(location("x=2023-02-29") == "1:11:10")
    assert(location("x=20:60:10") == "1:6:5")
}
test "ordered subtrees, literal numeric keys vs array indices" {
    let s = "[[pkg]]\n'lib.name'.01=[1,2]\n[[pkg]]\n'lib.name'.01=[3,4]\n"
    assert(query(s,"pkg[1].'lib.name'.01",false,false) == "[3,4]")
    assert(query(s,"pkg.0.'lib.name'.01.1",false,false) == "2")
    assert(query(s,"pkg.01",false,false) == "missing")
    assert(query(s,"pkg.18446744073709551616",false,false) == "missing")
}
test "TOML 1.1 e and x escapes" {
    let s = "a=\"\\e\\x41\\xe9\""
    assert(offset(Bytes.from_str(s),true) == 4)
    assert(shown(s) == "{\"a\":\"\\u001bAé\"}")
}
test "duplicate-key checks across reservation boundaries" {
    var s = StringBuilder.new()
    for i in 0..130 {
        s.push_str("k"+str.from_i64(i)+"=1\n")
        if i%8 == 0 { assert(!ok(s.finish()+"k0=2")) }
    }
}
test "21-byte TOML string boundary" {
    assert(quoted.raw("abcdefghijklmnopqrstu") == "\"abcdefghijklmnopqrstu\"")
    assert(quoted.raw("abcdefghijklmnopqrstuv") == "\"abcdefghijklmnopqrstuv\"")
    assert(quoted.raw("hi\"there\\end\n\r\t") == "\"hi\\\"there\\\\end\\n\\r\\t\"")
}
test "array tree order and offsets across 32-item boundaries" {
    for n in 29..68 {
        let a = "a=["+str.repeat("1,",n)+"'x']"
        assert(query(a,"a[-1]",false,false) == "\"x\"")
        assert(offset(Bytes.from_str("a=["+str.repeat("1,",n)+"?]"),false) == 3+n*2)
    }
}
test "decimal and radix scalar conversions" {
    assert(shown("x=[1e3,0x3f,0o75,0b111,-0.0,1e-5]") == "{\"x\":[1000.0,63,61,7,-0.0,1e-5]}")
    assert(!ok("x=0b_1") && !ok("x=1e+"))
}
test "reopening a header under the last array element leaves siblings intact" {
    let text = "[[a]]\nx=1\n[[a]]\nx=2\n[a.child]\nv=3\n[a.other]\nw=4"
    assert(query(text,"a[-1].child.v",false,false) == "3")
    assert(query(text,"a.0.x",false,false) == "1")
}
test "documents and paths nest 64 levels deep and no deeper" {
    for n in 60..70 {
        let pass = n <= 64
        assert(ok("a="+str.repeat("[",n)+"1"+str.repeat("]",n)) == pass)
        assert(ok("a="+str.repeat("{a=",n)+"1"+str.repeat("}",n)) == pass)
        assert(ok(str.repeat("a.",n-1)+"a=1") == pass)
        assert(ok("[["+str.repeat("a.",n-2)+"a]]") == pass)
        assert((path.validate("a"+str.repeat("[0]",n),"",false,false) >= 0) == pass)
    }
}
test "paths keep their segments before an equals sign" {
    let s = "a.'x=y'[-1].b"
    assert(path.validate(s+"=7","",false,true) == str.len(s))
    assert(path.validate(s,"",false,false) == str.len(s))
}
test "calendar and clock boundaries" {
    for year in 1996..2026 {
        assert(ok("d="+str.from_i64(year)+"-02-29") == (year%4 == 0))
    }
    assert(!ok("x=1900-02-29"))
    assert(ok("x=2017-01-01T05:29:60+05:30"))
    assert(!ok("x=2017-01-02T05:29:60+05:30"))
}
test "formatting is idempotent and preserves value and comments" {
    let raw = "# a\nx= [1,\n2, # b\n]\n[t]\na={c=3,b=2}"
    let once = format(raw)
    assert(format(once) == once && shown(once) == shown(raw))
    assert(str.count_byte(once,35) == 2)
}
test "batch and sequential edits agree" {
    let s = "a=1\r\n\r\nb=2\r\n"
    var p = core.init(Bytes.from_str(s),false); doc.parse(mut p)
    var o = cli.init(); o.ops.push("set"); o.expr.push("t.k=1"); o.ops.push("del"); o.expr.push("a")
    var out = Bytes.new(); assert(edit.edit_bytes(p,o,"test",mut out) == 0)
    assert(out.to_str() == change(change(s,"t.k=1"),"-a"))
}
test "TOML escapes across long string block boundaries" {
    for i in 0..121 {
        let a = str.repeat("b",i); let z = str.repeat("c",120-i)
        assert(quoted.raw(a+"é\t"+z) == "\""+a+"é\\t"+z+"\"")
        assert(quoted.raw(a+"\""+z) == "\""+a+"\\\""+z+"\"")
    }
}
test "bare key boundaries" {
    for i in 1..67 {
        let s = str.repeat("a-01_",i)
        assert(cst.key(s) == s)
        assert(cst.key(s+" ") == "\""+s+" \"")
    }
}
test "bracket index bounds" {
    assert(path.validate("a[9223372036854775807]","",false,false) > 0)
    assert(path.validate("a[-9223372036854775807]","",false,false) > 0)
    assert(path.validate("a[-9223372036854775808]","",false,false) < 0)
    assert(path.validate("a[18446744073709551616]","",false,false) < 0)
}
test "wide dotted subtrees removed without taking siblings" {
    var src = StringBuilder.new(); src.push_str("t = { ")
    for j in 0..130 { src.push_str("a.k"+str.from_i64(j)+" = 1, ") }
    src.push_str("keep = 2 }")
    assert(change(src.finish(),"-t.a") == "t = { keep = 2 }")
}
test "interior blank lines in multiline arrays" {
    let s = "x = [\n  1,\n\n  2,\n]\n"
    assert(format(s) == s)
}
