use std.str
use core
use core.{Parser,ch,bad}

// Store keys and string payloads JSON-escaped (without delimiters), so an
// escaped NUL and a literal backslash followed by u0000 remain distinct.
fn emit(mut out: Bytes, c: i64) {
    if c == 34 || c == 92 { out.push(92); out.push(c); return }
    if c >= 32 { out.push(c); return }
    out.push(92)
    if c == 8 { out.push(98) } else if c == 9 { out.push(116) } else if c == 10 { out.push(110) } else if c == 12 { out.push(102) } else if c == 13 { out.push(114) } else {
        out.push_str("u00")
        out.push(48+c/16); out.push(str.byte_at("0123456789abcdef",c%16))
    }
}
pub fn raw(s: str) -> str {
    var out = Bytes.with_capacity(str.len(s)+2)
    out.push(34)
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 127 { out.push_str("\\u007F") } else if c == 11 || (c >= 14 && c < 32) {
            out.push_str("\\u00"); out.push(48+c/16); out.push(str.byte_at("0123456789ABCDEF",c%16))
        } else { emit(mut out,c) }
    }
    out.push(34)
    out.to_str()
}
fn scalar(mut out: Bytes, c: i64) {
    if c < 128 { emit(mut out,c); return }
    if c >= 65536 { out.push(240 | (c >> 18)); out.push(128 | ((c >> 12)&63)) }
    else if c >= 2048 { out.push(224 | (c >> 12)) }
    if c >= 2048 { out.push(128 | ((c >> 6)&63)) } else { out.push(192 | (c >> 6)) }
    out.push(128 | (c&63))
}
fn escape(mut p: Parser, multi: bool, mut out: Bytes) {
    let c = ch(p,0)
    if c < 0 { bad(mut p,p.at,"unterminated escape"); return }
    if multi && (c == 32 || c == 9 || c == 10 || c == 13) {
        core.ws(mut p)
        if !core.nl(mut p) { bad(mut p,p.at,"a line-ending backslash must end its line"); return }
        core.ws(mut p)
        while core.nl(mut p) { core.ws(mut p) }
        return
    }
    p.at += 1
    if c == 34 || c == 92 || c == 98 || c == 116 || c == 110 || c == 102 || c == 114 { out.push(92); out.push(c); return }
    if p.old == 0 && c == 101 { emit(mut out,27); return }
    var n = 0
    if c == 117 { n = 4 } else if c == 85 { n = 8 } else if p.old == 0 && c == 120 { n = 2 }
    if n == 0 { bad(mut p,p.at-1,"invalid escape in a string"); return }
    var x = 0
    for j in 0..n {
        let v = core.hex(ch(p,0))
        if v > 15 { bad(mut p,p.at,"expected a hexadecimal digit in an escape"); return }
        x = x*16+v; p.at += 1
    }
    if x > 1114111 || (x >= 55296 && x <= 57343) { bad(mut p,p.at-n,"escape is not a Unicode scalar value"); return }
    scalar(mut out,x)
}
pub fn string_body(mut p: Parser, allow: bool) -> str {
    let q = ch(p,0)
    let multi = allow && ch(p,1) == q && ch(p,2) == q
    p.at += 1
    if multi { p.at += 2; core.nl(mut p) } else {
        // No escapes or JSON quoting needed: validate directly in the source.
        for i in p.at..p.b.len() {
            let c = p.b[i]
            if c == q {
                let start = p.at
                p.at = i+1
                if allow && p.spans_only == 1 { return "" }
                return p.b.slice_str(start,i-start)
            }
            if c < 32 || c == 127 || c == 92 || c == 34 { break }
        }
    }
    var out = Bytes.new()
    while p.err < 0 && p.at < p.b.len() {
        let c = p.b[p.at]
        if c == q {
            p.at += 1
            if !multi { return out.to_str() }
            if ch(p,0) == q && ch(p,1) == q {
                p.at += 2
                for i in 0..2 { if ch(p,0) == q { emit(mut out,q); p.at += 1 } }
                return out.to_str()
            }
            emit(mut out,q); continue
        }
        if c == 92 && q == 34 { p.at += 1; escape(mut p,multi,mut out); continue }
        if multi && (c == 13 || c == 10) && core.nl(mut p) { emit(mut out,10); continue }
        if (c < 32 && c != 9) || c == 127 { bad(mut p,p.at,"control character in a string"); break }
        emit(mut out,c); p.at += 1
    }
    bad(mut p,p.at,"unterminated string")
    ""
}
pub fn key_part(mut p: Parser) -> str {
    let c = ch(p,0)
    if c == 34 || c == 39 { return string_body(mut p,false) }
    if c < 0 { bad(mut p,p.at,"expected a key"); return "" }
    if !core.bare(c) { bad(mut p,p.at,"invalid character at the start of a key"); return "" }
    let start = p.at
    while p.at < p.b.len() && core.bare(p.b[p.at]) { p.at += 1 }
    p.b.slice_str(start,p.at-start)
}
