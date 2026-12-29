use std.str
use std.hash
use general
pub fn key_is_blank(c: i64) -> bool { c==32 || c==9 || c==10 }
pub fn digit(c: i64) -> bool { c>=48 && c<=57 }
pub fn alpha(c: i64) -> bool { (c | 32)>=97 && (c | 32)<=122 }
pub fn upper(c: i64) -> i64 { if c>=97 && c<=122 { return c-32 }; c }
fn blanks(d: Bytes, a: i64, e: i64) -> i64 {
    var p = a
    while p<e && key_is_blank(d[p]) { p += 1 }
    p
}
fn field_end(d: Bytes, a: i64, e: i64, sep: i64) -> i64 {
    var p = a
    if sep<0 {
        p = blanks(d,a,e)
        while p<e && !key_is_blank(d[p]) { p += 1 }
    } else { while p<e && d[p]!=sep { p += 1 } }
    p
}
fn key_skip_fields(d: Bytes, a: i64, e: i64, sep: i64, field: i64) -> i64 {
    var p = a
    var n = 1
    while p<e && n<field {
        p = field_end(d,p,e,sep)
        if sep>=0 && p<e { p += 1 }
        n += 1
    }
    p
}
pub fn cmp_month_val(d: Bytes, a: i64, e: i64) -> i64 {
    let p = blanks(d,a,e)
    if p+3>e { return 0 }
    let names = "JANFEBMARAPRMAYJUNJULAUGSEPOCTNOVDEC"
    for m in 0..12 {
        if upper(d[p])==str.byte_at(names,m*3) && upper(d[p+1])==str.byte_at(names,m*3+1) && upper(d[p+2])==str.byte_at(names,m*3+2) { return m+1 }
    }
    0
}
// Encode exact decimal comparison into lexicographic order. The explicit
// terminator reverses the prefix rule for negative fractional parts.
fn cmp_num_parse(mut d: Bytes, a: i64, e: i64, f: i64) {
    var p = blanks(d,a,e)
    let neg = p<e && d[p]==45
    if neg { p += 1 }
    while p<e && d[p]==48 { p += 1 }
    let start = p
    while p<e && digit(d[p]) { p += 1 }
    let stop = p
    if p<e && d[p]==46 { p += 1 }
    let frac = p
    while p<e && digit(d[p]) { p += 1 }
    var last = p
    while last>frac && d[last-1]==48 { last -= 1 }
    if start==stop && last==frac { d.push(128); return }
    var unit = 0
    if (f & 8)!=0 && p<e {
        var c = d[p]
        if c==107 || (f & 2)!=0 { c = upper(c) }
        for j in 0..10 { if c==str.byte_at("KMGTPEZYRQ",j) { unit = j+1 } }
    }
    var mask = 0
    if neg { mask = -1; d.push(127-unit) } else { d.push(129+unit) }
    d.push_u64_be((stop-start) ^ mask)
    for i in start..stop { d.push(d[i] ^ mask) }
    for i in frac..last { d.push(d[i] ^ mask) }
    d.push(mask)
}
pub fn key_ignored(c: i64, f: i64) -> bool {
    if (f & 1)!=0 { return !key_is_blank(c) && !alpha(c) && !digit(c) }
    (f & 16)!=0 && (c<32 || c>126)
}
fn cmp_transform_into(mut d: Bytes, a: i64, e: i64, f: i64) {
    for i in a..e {
        let c = d[i]
        if !key_ignored(c,f) {
            if (f & 2)!=0 { d.push(upper(c)) } else { d.push(c) }
        }
    }
}
pub fn key_extract(mut d: Bytes, start: i64, end: i64, o: Vec[i64], k: i64, seed: i64, mut spans: Vec[i64]) {
    let f = o[k+4]
    let sep = o[1]
    let field = key_skip_fields(d,start,end,sep,o[k])
    var a = field
    if (f & 1024)!=0 { a = blanks(d,a,end) }
    if o[k+1]>0 {
        let skip = o[k+1]-1
        if skip>=end-a { a = end } else { a += skip }
    }
    var e = end
    if o[k+2]!=0 {
        var p = field
        if o[k]!=o[k+2] { p = key_skip_fields(d,start,end,sep,o[k+2]) }
        if o[k+3]==0 { e = field_end(d,p,end,sep) }
        else {
            if (f & 2048)!=0 { p = blanks(d,p,end) }
            if o[k+3]<end-p { e = p+o[k+3] }
        }
    }
    if e<a { e = a }
    let pos = d.len()
    if (f & 72)!=0 { cmp_num_parse(d,a,e,f) }
    else if (f & 4)!=0 { general.cmp_general_key(d,a,e) }
    else if (f & 32)!=0 { d.push(cmp_month_val(d,a,e)) }
    else if (f & 128)!=0 {
        var tmp = Bytes.with_capacity(e-a)
        for i in a..e {
            let c = d[i]
            if !key_ignored(c,f) { if (f & 2)!=0 { tmp.push(upper(c)) } else { tmp.push(c) } }
        }
        d.push_u64_be(hash.wyhash_bytes(tmp,seed))
        d.push_u64_be(hash.wyhash_bytes(tmp,seed ^ 0x9e3779b97f4a7c15))
    } else if (f & 19)!=0 { cmp_transform_into(d,a,e,f) }
    else { spans.push(a); spans.push(e); return }
    spans.push(pos)
    spans.push(d.len())
}
