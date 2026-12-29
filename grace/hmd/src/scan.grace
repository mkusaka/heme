use std.str
pub fn at(s: str, i: i64) -> i64 {
    if i < 0 || i >= str.len(s) { return -1 }
    str.byte_at(s,i)
}
pub fn tail(s: str, i: i64) -> str { str.slice(s,i,str.len(s)) }
pub fn space(c: i64) -> bool { c == 32 || c == 9 }
pub fn ws(c: i64) -> bool { space(c) || c == 10 || c == 13 || c == 12 }
pub fn digit(c: i64) -> bool { c >= 48 && c <= 57 }
pub fn alpha(c: i64) -> bool { (c|32) >= 97 && (c|32) <= 122 }
pub fn punct(c: i64) -> bool { c >= 33 && c <= 126 && !alpha(c) && !digit(c) }
pub fn run(s: str, i: i64, c: i64) -> i64 {
    var j = i
    let n = str.len(s)
    while j < n && str.byte_at(s,j) == c { j += 1 }
    j-i
}
pub fn skip(s: str, i: i64) -> i64 {
    var j = i
    while ws(at(s,j)) { j += 1 }
    j
}
pub fn ltrim(s: str) -> str {
    var j = 0
    while space(at(s,j)) { j += 1 }
    tail(s,j)
}
pub fn rtrim(s: str) -> str {
    var j = str.len(s)
    while j > 0 && space(at(s,j-1)) { j -= 1 }
    str.slice(s,0,j)
}
pub fn trim(s: str) -> str { rtrim(ltrim(s)) }
pub fn escaped(s: str, k: i64) -> bool {
    var i = k
    while i > 0 && at(s,i-1) == 92 { i -= 1 }
    (k-i)%2 == 1
}
pub fn starts(s: str, i: i64, t: str) -> bool {
    if i < 0 || i+str.len(t) > str.len(s) { return false }
    for k in 0..str.len(t) { if str.byte_at(s,i+k) != str.byte_at(t,k) { return false } }
    true
}
pub fn contains(s: str, c: i64) -> bool {
    if c < 0 { return false }
    for k in 0..str.len(s) { if str.byte_at(s,k) == c { return true } }
    false
}
pub fn escape(s: str, f: i64) -> str {
    for i in 0..str.len(s) {
        let c = str.byte_at(s,i)
        if c == 38 || c == 60 || c == 62 || c == 34 || (f == 0 && c == 39) {
            var out = Bytes.with_capacity(str.len(s)+8)
            escape_into(out,s,0,str.len(s),f)
            return out.to_str()
        }
    }
    s
}
pub fn escape_into(mut out: Bytes, s: str, start: i64, end: i64, f: i64) {
    for i in start..end {
        let c = str.byte_at(s,i)
        if c == 38 { out.push_str("&amp;") } else if c == 60 { out.push_str("&lt;") } else if c == 62 { out.push_str("&gt;") } else if c == 34 { out.push_str("&quot;") } else if c == 39 && f == 0 { out.push_str("&#39;") } else { out.push(c) }
    }
}
pub fn scalar(c: i64) -> str {
    if c < 1 || c > 1114111 || (c >= 55296 && c <= 57343) { return "�" }
    var b = Bytes.new()
    if c < 128 { b.push(c) } else {
        if c < 2048 { b.push(192+(c>>6)) } else {
            if c < 65536 { b.push(224+(c>>12)) } else { b.push(240+(c>>18)); b.push(128+((c>>12)&63)) }
            b.push(128+((c>>6)&63))
        }
        b.push(128+(c&63))
    }
    b.to_str()
}
