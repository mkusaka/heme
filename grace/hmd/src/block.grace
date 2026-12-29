use std.str
use scan
use raw
pub fn indent(s: str) -> i64 {
    var col = 0
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 32 { col += 1 } else if c == 9 { col += 4-col%4 } else { break }
    }
    col
}
pub fn atx(t: str) -> i64 {
    let k = scan.run(t,0,35)
    if k == 0 || k > 6 || (k < str.len(t) && !scan.space(scan.at(t,k))) { return 0 }
    k
}
pub fn atx_body(t: str, k: i64) -> str {
    let s = scan.rtrim(t)
    let n = str.len(s)
    var j = n
    while j > k && scan.at(s,j-1) == 35 { j -= 1 }
    if j < n && scan.space(scan.at(s,j-1)) { return scan.trim(str.slice(s,k,j)) }
    scan.trim(scan.tail(s,k))
}
pub fn setext(t: str) -> i64 {
    let c = scan.at(t,0)
    if c != 61 && c != 45 { return 0 }
    if scan.run(t,0,c) != str.len(scan.rtrim(t)) { return 0 }
    if c == 61 { 1 } else { 2 }
}
pub fn fence(t: str) -> i64 {
    let c = scan.at(t,0)
    if c != 96 && c != 126 { return 0 }
    let k = scan.run(t,0,c)
    if k < 3 || (c == 96 && str.find_from(t,"`",k) >= 0) { return 0 }
    k
}
pub fn thematic(s: str) -> bool {
    let c = scan.at(s,0)
    if c != 45 && c != 42 && c != 95 { return false }
    var n = 0
    for k in 0..str.len(s) {
        let x = str.byte_at(s,k)
        if x == c { n += 1 } else if !scan.space(x) { return false }
    }
    n >= 3
}
// Marker length including punctuation, excluding padding.
pub fn marker(t: str) -> i64 {
    var j = 0
    while scan.digit(scan.at(t,j)) && j < 10 { j += 1 }
    let c = scan.at(t,j)
    if j == 0 { if c != 45 && c != 43 && c != 42 { return 0 } } else if j > 9 || (c != 46 && c != 41) { return 0 }
    if j+1 < str.len(t) && !scan.space(scan.at(t,j+1)) { return 0 }
    j+1
}
pub fn padding(t: str, m: i64, col: i64) -> i64 {
    var w = 0
    var k = m
    while scan.space(scan.at(t,k)) {
        if scan.at(t,k) == 9 { w += 4-(w+col)%4 } else { w += 1 }
        k += 1
    }
    if w > 4 || k == str.len(t) { return 1 }
    w
}
pub fn interrupts(s: str, in_item: bool) -> bool {
    if indent(s) >= 4 { return false }
    let t = scan.ltrim(s)
    if scan.at(t,0) == 62 || atx(t) > 0 || thematic(t) || fence(t) > 0 || raw.block_start(t,true) != 0 { return true }
    let m = marker(t)
    if m == 0 { return false }
    if in_item { return true }
    if m > 1 && str.parse_i64_or(str.slice(t,0,m-1),0) != 1 { return false }
    str.len(scan.rtrim(t)) > m
}
// col includes the whole last tab; spare counts its unconsumed columns.
pub fn advance(s: str, mut pos: i64, mut col: i64, mut spare: i64, limit: i64) -> i64 {
    let start = col-spare
    let end = start+limit
    while col < end && pos < str.len(s) {
        let c = str.byte_at(s,pos)
        if c == 32 { col += 1 } else if c == 9 { col += 4-col%4 } else { break }
        pos += 1
    }
    spare = if col > end { col-end } else { 0 }
    col-spare-start
}
pub fn task(s: str, f: i64) -> i64 {
    if f == 1 || scan.at(s,0) != 91 || scan.at(s,2) != 93 || !scan.space(scan.at(s,3)) { return 0 }
    let c = scan.at(s,1)
    if c == 32 { return 1 }
    if (c|32) == 120 { return 2 }
    0
}
pub fn task_label(t: i64, f: i64, web: bool) -> str {
    if t == 0 { return "" }
    if !web { if t == 2 { return "[x] " }; return "[ ] " }
    if f == 0 {
        if t == 2 { return "<input type=\"checkbox\" disabled checked> " }
        return "<input type=\"checkbox\" disabled> "
    }
    if t == 2 { return "<input checked=\"\" disabled=\"\" type=\"checkbox\"> " }
    "<input disabled=\"\" type=\"checkbox\"> "
}
