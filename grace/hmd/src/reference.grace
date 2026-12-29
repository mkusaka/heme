use std.str
use scan
use entity
use utf
use ucd
use data

pub fn label_key(s: str) -> str {
    let b = Bytes.from_str(s)
    var o = Bytes.new()
    var gap = false
    var i = 0
    var count = 0
    while i < b.len() {
        let c = utf.decode_utf8_unit(b,i,b.len())
        count += 1
        if count > 999 { return "" }
        if scan.space(c) || c == 10 || c == 13 { gap = o.len() > 0 } else {
            if gap { o.push(32); gap = false }
            if c < 128 { if scan.alpha(c) { o.push(c|32) } else { o.push(c) } } else {
                let expansion = data.expansion(c)
                if expansion != "" { o.push_str(expansion) } else { o.push_str(scan.scalar(ucd.fold(c))) }
            }
        }
        i += utf.width(c)
    }
    o.to_str()
}
pub fn label_end(s: str, open: i64) -> i64 {
    var i = open+1
    var count = 0
    var text = false
    while i < str.len(s) && count <= 999 {
        let c = str.byte_at(s,i)
        if c == 91 { return -1 }
        if c == 93 { if text { return i }; return -1 }
        if !scan.space(c) && c != 10 && c != 13 { text = true }
        if (c&192) != 128 { count += 1 }
        if c == 92 && scan.punct(scan.at(s,i+1)) { i += 1; count += 1 }
        i += 1
    }
    -1
}
fn title_end(s: str, start: i64) -> i64 {
    let q = scan.at(s,start)
    if q != 34 && q != 39 && q != 40 { return -1 }
    let end = if q == 40 { 41 } else { q }
    var k = start+1
    while k < str.len(s) {
        let c = str.byte_at(s,k)
        if c == end { return k }
        if q == 40 && c == 40 { return -1 }
        if c == 92 && scan.punct(scan.at(s,k+1)) { k += 1 }
        k += 1
    }
    -1
}
// Append a URL and title on success. Definitions end at EOL, inline targets at ')'.
pub fn destination(s: str, pos: i64, def: bool, mut target: StrVec) -> i64 {
    let n = str.len(s)
    var i = pos
    if def {
        while scan.space(scan.at(s,i)) { i += 1 }
        if scan.at(s,i) == 10 { i += 1; while scan.space(scan.at(s,i)) { i += 1 } }
    } else { i = scan.skip(s,pos) }
    var a = i
    var end = i
    if scan.at(s,i) == 60 {
        i += 1
        a = i
        while i < n && str.byte_at(s,i) != 62 {
            let c = str.byte_at(s,i)
            if c == 60 || c == 10 { return -1 }
            if c == 92 && scan.punct(scan.at(s,i+1)) { i += 1 }
            i += 1
        }
        if i == n { return -1 }
        end = i
        i += 1
    } else {
        var depth = 0
        while i < n {
            let c = str.byte_at(s,i)
            if c <= 32 || c == 127 { break }
            if c == 40 { depth += 1; if depth > 32 { return -1 } }
            if c == 41 { if depth == 0 { break }; depth -= 1 }
            if c == 92 && scan.punct(scan.at(s,i+1)) { i += 1 }
            i += 1
        }
        if depth != 0 || (def && a == i) { return -1 }
        end = i
    }
    var j = i
    while scan.space(scan.at(s,j)) { j += 1 }
    let next = scan.skip(s,j)
    let t = title_end(s,next)
    var title = false
    if next > i && t >= 0 {
        var k = t+1
        while scan.space(scan.at(s,k)) { k += 1 }
        if !def || k == n || scan.at(s,k) == 10 { j = k; title = true }
    }
    if def {
        if j < n && scan.at(s,j) != 10 { return -1 }
    } else {
        j = scan.skip(s,j)
        if scan.at(s,j) != 41 { return -1 }
    }
    target.push(entity.unescape(str.slice(s,a,end)))
    // Retain the opening quote as a presence byte, including for empty titles.
    if title { target.push(str.from_byte(scan.at(s,next))+entity.unescape(str.slice(s,next+1,t))) } else { target.push("") }
    if j < n { j += 1 }
    j
}
pub fn definition(lines: StrVec, start: i64, mut refs: StrVec, collect: bool) -> i64 {
    var parts = StrVec.new()
    var k = start
    while k < lines.len() {
        let line = scan.ltrim(lines.get(k))
        if line == "" { break }
        parts.push(line)
        k += 1
    }
    let s = parts.join("\n")
    let end = label_end(s,0)
    if end <= 1 || scan.at(s,end+1) != 58 { return 0 }
    let key = label_key(str.slice(s,1,end))
    if key == "" { return 0 }
    var dest = StrVec.new()
    let j = destination(s,end+2,true,dest)
    if j < 0 { return 0 }
    if collect { refs.push(key); refs.push(dest.get(0)); refs.push(dest.get(1)) }
    let count = str.count_byte(str.slice(s,0,j),10)
    if j == str.len(s) { return count+1 }
    count
}
pub fn resolve(s: str, open: i64, close: i64, refs: StrVec, mut dest: StrVec) -> i64 {
    let next = scan.at(s,close+1)
    if next == 40 {
        let i = destination(s,close+2,false,dest)
        if i >= 0 { return i }
    }
    if refs.len() == 0 { return -1 }
    var a = open
    var b = close
    var end = close+1
    if next == 91 && scan.at(s,close+2) == 93 { end += 2 } else if next == 91 {
        let j = label_end(s,close+1)
        if j >= 0 {
            end = j+1
            if j > close+2 { a = close+1; b = j }
        }
    }
    if a == open && label_end(s,open) != close { return -1 }
    let key = label_key(str.slice(s,a+1,b))
    var k = 0
    while k < refs.len() {
        if refs.get(k) == key { dest.push(refs.get(k+1)); dest.push(refs.get(k+2)); return end }
        k += 3
    }
    -1
}
