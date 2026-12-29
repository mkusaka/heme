use std.str
use regex

fn push_scalar(mut b: Bytes, x: i64) {
    if x < 128 { b.push(x); return }
    if x < 2048 { b.push(192 | (x>>6)) } else { b.push(224 | (x>>12)); b.push(128 | ((x>>6)&63)) }
    b.push(128 | (x&63))
}
fn digit(x: i64) -> i64 {
    if x>=48 && x<=57 { return x-48 }
    if (x|32)>=97 && (x|32)<=102 { return (x|32)-87 }
    99
}
pub fn unescape_replacement(s: str, fixed: bool) -> Bytes {
    let t = Bytes.from_str(s)
    if fixed || t.find_byte(92,0)<0 { return Bytes.from_str(s) }
    var b = Bytes.with_capacity(t.len()); var i = 0
    while i<t.len() {
        let x = t[i]; i += 1
        if x!=92 { b.push(x); continue }
        if i==t.len() { return Bytes.from_str(s) }
        let c = t[i]; i += 1
        if c==110 { b.push(10) } else if c==114 { b.push(13) } else if c==116 { b.push(9) } else if c==98 { b.push(8) } else if c==102 { b.push(12) }
        else if c==92 || c==34 || c==39 { b.push(c) }
        else {
            var n = 2; var radix = 16
            if c==117 { n = 4 } else if c>=48 && c<=55 { radix = 8; i -= 1; if c<=51 && i+2<t.len() && digit(t[i+2])<8 { n = 3 } } else if c!=120 { return Bytes.from_str(s) }
            if i+n>t.len() { return Bytes.from_str(s) }
            var cp = 0
            for j in i..i+n { let d = digit(t[j]); if d>=radix { return Bytes.from_str(s) }; cp = cp*radix+d }
            if cp>=55296 && cp<=57343 { return Bytes.from_str(s) }
            push_scalar(mut b,cp); i += n
        }
    }
    b
}
fn meta(x: i64) -> bool {
    x==92 || x==46 || x==42 || x==43 || x==63 || x==94 || x==36 || x==40 || x==41 || x==91 || x==93 || x==123 || x==125 || x==124
}
pub fn literal(p: Bytes, o: Vec[i64]) -> bool {
    if o[5]!=0 || o[8]!=0 || p.len()==0 { return false }
    if o[0]==0 { for i in 0..p.len() { if meta(p[i]) { return false } } }
    true
}
pub fn build_pattern(p: Bytes, o: Vec[i64]) -> Bytes {
    var b = Bytes.new()
    if literal(p,o) { return b }
    if o[5]!=0 || (o[0]==0 && (o[6]!=0 || o[7]!=0)) {
        b.push_str("(?")
        if o[5]!=0 { b.push(105) }
        if o[0]==0 && o[6]!=0 { b.push(109) }
        if o[0]==0 && o[7]!=0 { b.push(115) }
        b.push(41)
    }
    if o[8]!=0 { b.push_str("\\b(?:") }
    for i in 0..p.len() { if o[0]!=0 && meta(p[i]) { b.push(92) }; b.push(p[i]) }
    if o[8]!=0 { b.push_str(")\\b") }
    b
}
pub fn range(a: i64,b: i64) -> str { " (bytes "+str.from_i64(a)+".."+str.from_i64(b)+")" }
fn bad(s: str,a: i64,b: i64) -> str { s+" in replacement template"+range(a,b) }
// Pairs are either a template byte range or (-1, capture index).
pub fn compile_cap_template(r: Vec[i64], t: Bytes, mut parts: Vec[i64]) -> str {
    var i = 0; var lit = 0
    while i<t.len() {
        let start = i; i += 1
        if t[start]!=36 || i==t.len() { continue }
        if t[i]==36 { parts.push(lit); parts.push(i); i += 1; lit=i; continue }
        let brace = t[i]==123
        if brace { i += 1 }
        let a = i; var idx = 0; var num = true; var sig = a
        while i<t.len() {
            let c = t[i]
            if !regex.ident(c) && !(brace && (c>=128 || c==46 || c==91 || c==93)) { break }
            if c<48 || c>57 { num = false } else if idx<10000000 { idx = idx*10+c-48 }
            if i==sig && c==48 { sig += 1 }
            i += 1
        }
        let end = i
        if brace {
            if i==t.len() || t[i]!=125 { return bad("unclosed `"+"$"+"{` capture reference",start,t.len()) }
            i += 1
            if a==end { return bad("empty `"+"$"+"{}` capture reference",start,i) }
        }
        if a==end { continue }
        if end-sig>20 { num=false }
        if num && end-sig==20 { let top = "18446744073709551615"; for j in 0..20 { let d=t[sig+j]-str.byte_at(top,j); if d>0 { num=false }; if d!=0 { break } } }
        if num { if idx>r[2] { return bad("capture group index out of range",start,i) } }
        else {
            idx=regex.nameIndex(r,t,a,end)
            if idx<0 { return bad("unknown capture group name",start,i) }
        }
        if lit<start { parts.push(lit); parts.push(start) }
        parts.push(-1); parts.push(idx); lit=i
    }
    if lit<t.len() { parts.push(lit); parts.push(t.len()) }
    ""
}
