use std.simd.{u8x32}
use std.bits

pub fn is_word_space(cp: i64) -> bool {
    if cp < 5760 { return cp == 32 || (cp >= 9 && cp <= 13) || cp == 160 }
    cp == 5760 || (cp >= 8192 && cp <= 8202) || cp == 8232 || cp == 8233 || cp == 8239 || cp == 8287 || cp == 8288 || cp == 12288
}
pub fn count_word_starts(wm: i64, prev: i64) -> i64 {
    bits.popcnt(wm & (((wm << 1) | prev) ^ -1))
}
pub fn ascii_ws(v: u8x32, utf: bool) -> i64 {
    let ws = v.eq(u8x32.splat(32)).bitmask() | (v.ge(u8x32.splat(9)).bitmask() & v.le(u8x32.splat(13)).bitmask())
    if utf { return ws }
    ws | v.eq(u8x32.splat(160)).bitmask()
}
// Mask of scalars potentially representing non-ASCII white space.
pub fn has_ws_lead(v: u8x32) -> i64 {
    v.eq(u8x32.splat(194)).bitmask() | v.eq(u8x32.splat(225)).bitmask() | v.eq(u8x32.splat(226)).bitmask() | v.eq(u8x32.splat(227)).bitmask()
}
pub fn mask64_of(lo: i64, hi: i64) -> i64 { lo | (hi << 32) }
fn ge64(a: u8x32, b: u8x32, n: i64) -> i64 {
    mask64_of(a.ge(u8x32.splat(n)).bitmask(),b.ge(u8x32.splat(n)).bitmask())
}
fn eq64(a: u8x32, b: u8x32, n: i64) -> i64 {
    mask64_of(a.eq(u8x32.splat(n)).bitmask(),b.eq(u8x32.splat(n)).bitmask())
}
// Combine exceptional ranges before reduction. F0 is frequent in emoji,
// so check it on the main path, not via the full set of boundary checks.
fn exceptional(v: u8x32) -> i64 {
    (v.ge(u8x32.splat(192)).bitmask() & v.lt(u8x32.splat(194)).bitmask()) | v.eq(u8x32.splat(224)).bitmask() | v.eq(u8x32.splat(237)).bitmask() | v.ge(u8x32.splat(244)).bitmask()
}
// Require exact continuation positions, including no lead crossing byte 63.
// Return -1 for malformed or split spans, otherwise the continuation count.
pub fn validate_count_utf8_span(a: u8x32, b: u8x32, high: i64) -> i64 {
    let lead = ge64(a,b,192)
    let three = ge64(a,b,224)
    let four = ge64(a,b,240)
    if lead < 0 || (three >> 62) != 0 || (four >> 61) != 0 { return -1 }
    let cont = high ^ lead
    if cont != ((lead << 1) | (three << 2) | (four << 3)) { return -1 }
    if (exceptional(a) | exceptional(b)) != 0 {
        if lead != ge64(a,b,194) || ge64(a,b,245) != 0 { return -1 }
        if ((eq64(a,b,244) << 1) & ge64(a,b,144)) != 0 { return -1 }
        let above = ge64(a,b,160)
        if ((eq64(a,b,224) << 1) & (above ^ -1)) != 0 || ((eq64(a,b,237) << 1) & above) != 0 { return -1 }
    }
    if four != 0 {
        let above = ge64(a,b,144)
        if ((eq64(a,b,240) << 1) & (above ^ -1)) != 0 { return -1 }
    }
    bits.popcnt(cont)
}
