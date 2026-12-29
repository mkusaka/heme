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
