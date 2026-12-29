use std.str
use core
use core.{Parser}
pub fn hws(c: i64) -> bool { c == 32 || c == 9 }
pub fn start(b: Bytes, pos: i64) -> i64 {
    var i = pos
    while i > 0 && b[i-1] != 10 { i -= 1 }
    i
}
pub fn end(b: Bytes, pos: i64) -> i64 {
    let i = b.find_byte(10,pos)
    if i < 0 { return b.len() }
    i+1
}
pub fn content(b: Bytes, pos: i64) -> i64 {
    var i = end(b,pos)
    if i > 0 && b[i-1] == 10 { i -= 1 }
    if i > 0 && b[i-1] == 13 { i -= 1 }
    i
}
pub fn skip(b: Bytes, pos: i64) -> i64 {
    var i = pos
    while i < b.len() && hws(b[i]) { i += 1 }
    i
}
pub fn trim(b: Bytes, pos: i64) -> i64 {
    var i = pos
    while i > 0 && hws(b[i-1]) { i -= 1 }
    i
}
pub fn blank_before(b: Bytes, pos: i64) -> i64 {
    if pos == 0 || b[pos-1] != 10 { return pos }
    let s = start(b,pos-1)
    if skip(b,s) == content(b,s) { return s }
    pos
}
pub fn section_start(p: Parser, id: i64) -> i64 {
    var i = p.nodes[id+11]
    while i > 0 {
        let s = start(p.b,i-1)
        let k = skip(p.b,s)
        if k >= i || p.b[k] != 35 { break }
        i = s
    }
    i
}
pub fn eol(b: Bytes) -> str {
    let i = b.find_byte(10,0)
    if i > 0 && b[i-1] == 13 { return "\r\n" }
    "\n"
}
pub fn ancestor(p: Parser, id: i64, upper: i64) -> bool {
    var i = id
    while i > upper { i = p.nodes[i+1] }
    i == upper
}
pub fn key(s: str) -> str {
    let n = str.len(s)
    if n == 0 { return "\"\"" }
    for i in 0..n { if !core.bare(str.byte_at(s,i)) { return "\""+str.replace_all(s,str.from_byte(127),"\\u007f")+"\"" } }
    s
}
pub fn join(q: Parser, a: i64, b: i64) -> str {
    var parts = StrVec.new()
    for j in a..b { if q.nodes[j] == 0 { parts.push(key(q.keys.get(j))) } }
    parts.join(".")
}
// Return the direct source entries, including those grouped under dotted
// prefixes. Skip complete nested values by their end offsets.
pub fn members(p: Parser, id: i64) -> Vec[i64] {
    var v: Vec[i64] = Vec.new()
    let stop = p.nodes[id+7]
    var i = id+12
    var next = p.nodes[id+6]+1
    while i < p.nodes.len() && p.nodes[i+5] < stop {
        if p.nodes[i] >= 3 && p.nodes[i+5] >= next {
            v.push(i); next = p.nodes[i+7]
        }
        i += 12
    }
    v
}
pub fn comma(b: Bytes, a: i64, z: i64) -> i64 {
    var i = a
    while i < z {
        if b[i] == 44 { return i }
        if b[i] == 35 { i = end(b,i) } else { i += 1 }
    }
    -1
}
pub fn multiline(p: Parser, id: i64, items: Vec[i64]) -> bool {
    var i = p.nodes[id+6]+1
    for j in 0..items.len() {
        let k = items[j]
        let lf = p.b.find_byte(10,i)
        if lf < 0 { return false }
        if lf < p.nodes[k+5] { return true }
        i = p.nodes[k+7]
    }
    let lf = p.b.find_byte(10,i)
    lf >= 0 && lf < p.nodes[id+7]
}
pub fn append_span(mut out: Bytes, b: Bytes, a: i64, z: i64) {
    if z > a {
        let at = out.len()
        out.reserve(z-a)
        out.set_len(at+(z-a))
        out.copy_from(at,b,a,z-a)
    }
}
pub fn splice(mut out: Bytes, b: Bytes, a: i64, z: i64, replacement: str) {
    append_span(mut out,b,0,a); out.push_str(replacement); append_span(mut out,b,z,b.len())
}
