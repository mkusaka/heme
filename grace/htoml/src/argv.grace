use std.str
pub fn decode_utf8_unit(b: Bytes, p: i64, end: i64) -> i64 {
    let a = b[p]
    if a < 128 { return a }
    let bad = 2147483648 + a
    if a < 194 || a > 244 { return bad }
    var n = 2
    if a >= 240 { n = 4 } else if a >= 224 { n = 3 }
    if p+n > end { return bad }
    var c = a & (127 >> n)
    for i in 1..n {
        let x = b[p+i]
        if x < 128 || x > 191 { return bad }
        c = c*64 + (x & 63)
    }
    if (n == 3 && c < 2048) || (n == 4 && c < 65536) || (c >= 55296 && c <= 57343) || c > 1114111 { return bad }
    c
}
pub fn width(c: i64) -> i64 {
    if c < 128 || c > 1114111 { return 1 }
    if c < 2048 { return 2 }
    if c < 65536 { return 3 }
    4
}
pub fn hex(x: i64) -> str {
    let digits = "0123456789abcdef"
    let h = x/16
    let l = x%16
    str.slice(digits,h,h+1)+str.slice(digits,l,l+1)
}
pub fn display_safe(path: str) -> str {
    let b = Bytes.from_str(path)
    var out = StringBuilder.new()
    var p = 0
    while p < b.len() {
        let c = decode_utf8_unit(b,p,b.len())
        if c > 1114111 { out.push_str("\\x"+hex(b[p])) } else {
            for k in 0..width(c) { out.push_byte(b[p+k]) }
        }
        p += width(c)
    }
    out.finish()
}
pub fn invalid_at(b: Bytes) -> i64 {
    var mask = 0
    for i in 0..b.len() { mask = mask | b[i] }
    if mask < 128 { return -1 }
    var p = 0
    while p < b.len() {
        // Mixed UTF-8: skip ASCII runs without decoding individual units.
        while p < b.len() && b[p] < 128 { p += 1 }
        if p == b.len() { break }
        let c = decode_utf8_unit(b,p,b.len())
        if c > 1114111 {
            let x = b[p]
            if x < 194 || x > 244 { return p }
            var j = p+1
            if j < b.len() {
                let y = b[j]
                if (x == 224 && y < 160) || (x == 237 && y >= 160) || (x == 240 && y < 144) || (x == 244 && y >= 144) { return j }
            }
            while j < b.len() && b[j] >= 128 && b[j] < 192 { j += 1 }
            return j
        }
        p += width(c)
    }
    -1
}
