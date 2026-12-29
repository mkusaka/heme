use std.str
use data
use scan
pub fn end_at(s: str, i: i64) -> i64 {
    var j = i+1
    let n = str.len(s)
    while j < n && j-i <= 33 {
        let c = str.byte_at(s,j)
        if c == 59 { return j+1 }
        if !scan.alpha(c) && !scan.digit(c) && c != 35 { break }
        j += 1
    }
    i
}
pub fn lookup(key: str) -> str {
    if scan.at(key,0) != 35 { return data.named(key) }
    var base = 10
    var i = 1
    if (scan.at(key,1)|32) == 120 { base = 16; i += 1 }
    let n = str.len(key)
    if n <= i || n > 8 { return "" }
    var x = 0
    while i < n {
        let c = str.byte_at(key,i)
        if scan.digit(c) { x = x*base+c-48 } else if base == 16 && (c|32) >= 97 && (c|32) <= 102 { x = x*16+(c|32)-87 } else { return "" }
        i += 1
    }
    scan.scalar(x)
}
pub fn unescape(s: str) -> str {
    var b = Bytes.with_capacity(str.len(s))
    var i = 0
    while i < str.len(s) {
        let c = str.byte_at(s,i)
        if c == 92 && scan.punct(scan.at(s,i+1)) { i += 1; b.push(str.byte_at(s,i)) } else if c == 38 {
            let j = end_at(s,i)
            if j > i {
                let t = lookup(str.slice(s,i+1,j-1))
                if t != "" { b.push_str(t); i = j; continue }
            }
            b.push(c)
        } else { b.push(c) }
        i += 1
    }
    b.to_str()
}
