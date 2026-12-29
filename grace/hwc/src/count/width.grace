use count.unicode

// Unsigned counters are stored as i64 bit patterns. Split carries so checked
// arithmetic is safe even when the result crosses the sign bit.
pub fn sat_add(a: i64, b: i64) -> i64 {
    let low = (a & 4294967295) + (b & 4294967295)
    let high = ((a >> 32) & 4294967295) + ((b >> 32) & 4294967295) + (low >> 32)
    if high > 4294967295 { return -1 }
    (high << 32) | (low & 4294967295)
}
pub fn larger(a: i64, b: i64) -> i64 {
    if (a ^ (1 << 63)) > (b ^ (1 << 63)) { a } else { b }
}
fn in_range(x: i64, lo: i64, hi: i64) -> bool { x >= lo && x <= hi }
pub fn char_width(x: i64, utf: bool) -> i64 {
    if in_range(x,32,126) { return 1 }
    if !utf || x < 128 || x >= 1114112 || in_range(x,55296,57343) { return 0 }
    if in_range(x,0x2630,0x2637) || in_range(x,0x268a,0x268f) || in_range(x,0x1d300,0x1d356) || in_range(x,0x1d360,0x1d376) || in_range(x,0x1f1e6,0x1f1ff) { return 1 }
    if in_range(x,0x3248,0x324f) { return 2 }
    if x == 0x1171e { return 0 }
    if x < 131072 { return unicode.grapheme_entry(x) }
    if in_range(x,917504,921599) { return unicode.grapheme_entry(x-786432) }
    if x < 262144 && (x & 65535) < 65534 { return 2 }
    1
}
pub fn fast_utf8_width(x: i64) -> i64 {
    if in_range(x,160,767) { return 1 }
    if in_range(x,0x4e00,0x9fff) || in_range(x,0xac00,0xd7a3) { return 2 }
    char_width(x,true)
}
