// Shared adapters for Blood's TOML unit tests. Not imported by the CLI.
use std.str
use core
use doc
use path
use json
use fmt
use cli
use edit
pub fn offset(b: Bytes, old: bool) -> i64 {
    var p = core.init(b,old); doc.parse(mut p); p.err
}
pub fn query(text: str, key: str, tagged: bool, old: bool) -> str {
    var p = core.init(Bytes.from_str(text),old)
    doc.parse(mut p)
    if p.err >= 0 { return core.location(p.b,p.err,false)+" "+p.msg }
    var id = 0
    if key != "" { id = path.select(p,key) }
    if id < 0 { return "missing" }
    var out = Bytes.new(); json.encode_json_into(p,id,tagged,mut out); out.to_str()
}
pub fn shown(text: str) -> str { query(text,"",false,false) }
pub fn scalar(raw: str, kind: str, value: str, modern: bool) -> bool {
    let text = "a = "+raw
    let expected = "{\"type\":\""+kind+"\",\"value\":\""+value+"\"}"
    if query(text,"a",true,false) != expected { return false }
    if modern { return offset(Bytes.from_str(text),true) >= 0 }
    query(text,"a",true,true) == expected
}
pub fn rejected(raw: str, pos: i64) -> bool {
    let parts = str.split(raw,"<NUL>")
    var b = Bytes.from_str("a = ")
    for i in 0..parts.len() { if i > 0 { b.push(0) }; b.push_str(parts.get(i)) }
    offset(b,false) == pos+4 && offset(b,true) == pos+4
}
pub fn change(text: str, expr: str) -> str {
    var p = core.init(Bytes.from_str(text),false); doc.parse(mut p)
    assert(p.err < 0)
    var o = cli.init()
    if str.starts_with(expr,"-") { o.ops.push("del"); o.expr.push(str.slice(expr,1,str.len(expr))) }
    else { o.ops.push("set"); o.expr.push(expr) }
    var out = Bytes.new(); assert(edit.edit_bytes(p,o,"test",mut out) == 0); out.to_str()
}
pub fn set_value(text: str, key: str, v: str) -> str { change(text,key+"="+v) }
pub fn delete_path(text: str, key: str) -> str { change(text,"-"+key) }
pub fn layout(text: str, indent: i64, sort: bool) -> str {
    var p = core.init(Bytes.from_str(text),false); doc.parse(mut p); assert(p.err < 0)
    var out = Bytes.new(); fmt.format(p,indent,sort,mut out); out.to_str()
}
pub fn format(text: str) -> str { layout(text,2,false) }
