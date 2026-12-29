use std.str
use std.collections.{StrMap}
pub struct Parser {
    pub spans_only: i64, pub b: Bytes, pub at: i64, pub old: i64, pub err: i64, pub msg: str,
    pub nodes: Vec[i64], pub keys: StrVec, pub vals: StrVec, pub stmts: Vec[i64], pub wide: i64, pub direct: StrMap, pub lookup: StrMap
}
pub fn init(b: Bytes, old: bool) -> Parser {
    var nodes: Vec[i64] = Vec.new()
    var stmts: Vec[i64] = Vec.new()
    var version = 0
    if old { version = 1 }
    Parser { spans_only:0, b:b, at:0, old:version, err:-1, msg:"", nodes:nodes, keys:StrVec.new(), vals:StrVec.new(), stmts:stmts, wide:-1, direct:StrMap.new(), lookup:StrMap.new() }
}
// Retain capacity, not the previous document.
pub fn reset(mut p: Parser, b: Bytes) {
    p.b = b; p.at = 0; p.err = -1; p.msg = ""
    p.nodes.clear(); p.stmts.clear(); p.keys.clear(); p.vals.clear()
    p.lookup.clear(); p.direct.clear(); p.wide = -1
}
pub fn ch(p: Parser, k: i64) -> i64 {
    let i = p.at+k
    if i >= p.b.len() { return -1 }
    p.b[i]
}
pub fn bad(mut p: Parser, i: i64, msg: str) {
    if p.err < 0 { p.err = i; p.msg = msg }
}
pub fn location(b: Bytes, at: i64, path: bool) -> str {
    var line = 1
    var col = 1
    for i in 0..at {
        if b[i] == 10 { line += 1; col = 1 } else if b[i] < 128 || b[i] >= 192 { col += 1 }
    }
    if path { return "column "+str.from_i64(col) }
    str.from_i64(line)+":"+str.from_i64(col)
}
pub fn diagnostic(p: Parser, label: str) -> str {
    "htoml: "+label+":"+location(p.b,p.err,false)+": "+p.msg+" (byte "+str.from_i64(p.err)+")"
}
pub fn ws(mut p: Parser) {
    while p.at < p.b.len() && (p.b[p.at] == 32 || p.b[p.at] == 9) { p.at += 1 }
}
pub fn nl(mut p: Parser) -> bool {
    if ch(p,0) == 13 && ch(p,1) == 10 { p.at += 2; return true }
    if ch(p,0) == 10 { p.at += 1; return true }
    false
}
pub fn comment(mut p: Parser) {
    if ch(p,0) != 35 { return }
    while p.at < p.b.len() {
        let c = p.b[p.at]
        if c == 10 || (c == 13 && ch(p,1) == 10) { break }
        if (c < 32 && c != 9) || c == 127 { bad(mut p,p.at,"control character in a comment"); return }
        p.at += 1
    }
}
pub fn skip(mut p: Parser) {
    while p.err < 0 { ws(mut p); comment(mut p); if !nl(mut p) { break } }
}
pub fn digit(c: i64) -> bool { c >= 48 && c <= 57 }
pub fn hex(c: i64) -> i64 {
    if digit(c) { return c-48 }
    if c >= 65 && c <= 70 { return c-55 }
    if c >= 97 && c <= 102 { return c-87 }
    99
}
pub fn bare(c: i64) -> bool { digit(c) || c == 45 || c == 95 || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) }
