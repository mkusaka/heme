use std.sys
use std.bits
use std.str
use std.simd.{u8x32}
use count.words
use count.width
use count.max_line

// Wants bits in print order: lines 1, words 2, chars 4, bytes 8, max_line 16.
// Counts slots 0..4 follow that order. State: in_word, linepos, need, cp,
// lo, hi, UTF-8. Keep the same state for scalar, SIMD and split scans.
pub fn new_counts(utf: bool) -> Vec[i64] {
    var c: Vec[i64] = Vec.zeroed(12)
    c[9] = 128
    c[10] = 191
    if utf { c[11] = 1 }
    c
}
pub fn locale_encoding(name: str) -> bool {
    let dot = str.find(name,".")
    if dot < 0 { return false }
    var end = str.find(name,"@")
    if end < 0 { end = str.len(name) }
    if dot >= end { return false }
    let code = str.to_lower(str.slice(name,dot+1,end))
    code == "utf8" || code == "utf-8"
}
pub fn encoding_for_os(os: i64, name: str) -> bool { (os == 2 && name == "") || locale_encoding(name) }
pub fn encoding() -> bool {
    let all = sys.env("LC_ALL")
    if all != "" { return locale_encoding(all) }
    let ctype = sys.env("LC_CTYPE")
    if ctype != "" { return locale_encoding(ctype) }
    encoding_for_os(0,sys.env("LANG"))
}
pub fn stat_sized(w: i64, utf: bool) -> bool { (w & 19) == 0 && (w & 12) != 0 && (!utf || (w & 4) == 0) }
pub fn lines_only(w: i64) -> bool { (w & 23) == 1 }
pub fn chars_only(w: i64) -> bool { (w & 22) == 4 }
pub fn add(mut c: Vec[i64], other: Vec[i64]) {
    for i in 0..4 { c[i] = width.sat_add(c[i],other[i]) }
    c[4] = width.larger(c[4],other[4])
}
fn word_error(mut c: Vec[i64], w: i64) {
    if (w & 2) != 0 && c[5] == 0 { c[1] = width.sat_add(c[1],1); c[5] = 1 }
}
fn end_pending(mut c: Vec[i64], w: i64) {
    if c[7] != 0 {
        c[7] = 0; c[8] = 0; c[9] = 128; c[10] = 191
        word_error(mut c,w)
    }
}
pub fn finish(mut c: Vec[i64], w: i64) {
    c[4] = width.larger(c[4],c[6])
    end_pending(mut c,w)
}
fn start_utf8_lead(mut c: Vec[i64], b: i64) {
    if b < 224 { c[7] = 1; c[8] = b & 31 }
    else if b < 240 {
        c[7] = 2; c[8] = b & 15
        if b == 224 { c[9] = 160 }
        if b == 237 { c[10] = 159 }
    } else {
        c[7] = 3; c[8] = b & 7
        if b == 240 { c[9] = 144 }
        if b == 244 { c[10] = 143 }
    }
}
fn word_char(mut c: Vec[i64], cp: i64, w: i64) {
    if (w & 2) == 0 { return }
    if words.is_word_space(cp) { c[5] = 0 } else { word_error(mut c,w) }
}
pub fn step(mut c: Vec[i64], b: i64, w: i64) {
    if b == 10 && (w & 1) != 0 { c[0] = width.sat_add(c[0],1) }
    var cp = b
    if c[7] > 0 && b >= c[9] && b <= c[10] {
        c[8] = (c[8] << 6) | (b & 63)
        c[7] -= 1; c[9] = 128; c[10] = 191
        if c[7] != 0 { return }
        cp = c[8]
    } else {
        end_pending(mut c,w)
        if c[11] == 1 && b >= 128 {
            if b >= 194 && b <= 244 { start_utf8_lead(mut c,b) } else { word_error(mut c,w) }
            return
        }
    }
    if (w & 4) != 0 { c[2] = width.sat_add(c[2],1) }
    word_char(mut c,cp,w)
    if (w & 16) == 0 { return }
    if cp == 10 || cp == 12 || cp == 13 {
        c[4] = width.larger(c[4],c[6]); c[6] = 0
    } else if cp == 9 { c[6] = width.sat_add(c[6],8-(c[6] & 7)) }
    else { c[6] = width.sat_add(c[6],width.char_width(cp,c[11] == 1)) }
}
// If a block ends mid-scalar, leave its lead for the next block. Otherwise
// inputs consisting entirely of three-byte scalars would never use SIMD.
fn backoff(d: Bytes, end: i64) -> i64 {
    if d[end-1] < 128 { return 0 }
    if d[end-1] >= 192 { return 1 }
    if d[end-2] >= 224 { return 2 }
    if (d[end-2] & 192) == 128 && d[end-3] >= 240 { return 3 }
    0
}
// Fused scan_chars_only, scan_words_fast and scan_max_line block kernel.
// Returns the number of bytes consumed, or zero to retry with step.
fn block(mut c: Vec[i64], d: Bytes, at: i64, w: i64) -> i64 {
    let a = u8x32.load(d,at)
    var b = u8x32.load(d,at+32)
    let utf = c[11] == 1
    var hard = 0
    var span = 64
    if utf {
        let tail = backoff(d,at+64)
        span -= tail
        if tail >= 1 { b = b.with_lane(31,0) }
        if tail >= 2 { b = b.with_lane(30,0) }
        if tail >= 3 { b = b.with_lane(29,0) }
    }
    var chars = span
    if utf {
        let high = words.mask64_of(a.ge(u8x32.splat(128)).bitmask(),b.ge(u8x32.splat(128)).bitmask())
        if high != 0 {
            let n = words.validate_count_utf8_span(a,b,high)
            if n < 0 { return 0 }
            chars -= n
            if (w & 16) != 0 { hard = words.mask64_of(a.ge(u8x32.splat(194)).bitmask(),b.ge(u8x32.splat(194)).bitmask()) }
            else if (w & 2) != 0 { hard = words.mask64_of(words.has_ws_lead(a),words.has_ws_lead(b)) }
        }
    }
    if (w & 1) != 0 { c[0] = width.sat_add(c[0],a.eq(u8x32.splat(10)).count_ones()+b.eq(u8x32.splat(10)).count_ones()) }
    if (w & 4) != 0 { c[2] = width.sat_add(c[2],chars) }
    var spaces = 0
    if hard != 0 || (w & 16) != 0 { spaces = max_line.resolve_hard_max_line64(mut c,d,at,a,b,hard,(w & 16) != 0) }
    if (w & 2) != 0 {
        spaces = spaces | words.mask64_of(words.ascii_ws(a,utf),words.ascii_ws(b,utf))
        var wm = spaces ^ -1
        if span < 64 { wm = wm & (0x7fffffffffffffff >> (63-span)) }
        c[1] = width.sat_add(c[1],words.count_word_starts(wm,c[5]))
        c[5] = (wm >> (span-1)) & 1
    }
    span
}
// With three bytes of lookbehind the continuation test has no block
// boundary cases. Keep predicates in vector lanes until the final reduction.
fn chars_prefix(mut c: Vec[i64], d: Bytes) -> i64 {
    if d.len() < 64 { return 0 }
    var i = block(mut c,d,0,4)
    if i == 0 { return 0 }
    var chars = 0
    while i+32 <= d.len() {
        let x = u8x32.load(d,i)
        let cont = x.ge(u8x32.splat(128)).bitmask() & x.lt(u8x32.splat(192)).bitmask()
        let p = u8x32.load(d,i-1)
        let q = u8x32.load(d,i-2)
        let r = u8x32.load(d,i-3)
        let need = p.ge(u8x32.splat(192)).bitmask() | q.ge(u8x32.splat(224)).bitmask() | r.ge(u8x32.splat(240)).bitmask()
        let bad = (x.ge(u8x32.splat(192)).bitmask() & x.lt(u8x32.splat(194)).bitmask()) | x.ge(u8x32.splat(245)).bitmask()
        let overlong = (p.eq(u8x32.splat(224)).bitmask() & x.lt(u8x32.splat(160)).bitmask()) | (p.eq(u8x32.splat(240)).bitmask() & x.lt(u8x32.splat(144)).bitmask())
        let excluded = (p.eq(u8x32.splat(237)).bitmask() & x.ge(u8x32.splat(160)).bitmask()) | (p.eq(u8x32.splat(244)).bitmask() & x.ge(u8x32.splat(144)).bitmask())
        if ((need ^ cont) | bad | overlong | excluded) != 0 { break }
        chars += 32-bits.popcnt(cont)
        i += 32
    }
    // Hand an unfinished scalar back to the regular decoder, including
    // when the next vector failed validation on its first continuation.
    let tail = backoff(d,i)
    if tail > 0 { chars -= 1; i -= tail }
    c[2] = width.sat_add(c[2],chars)
    i
}
fn ascii_spaces(v: u8x32) -> i64 {
    v.eq(u8x32.splat(32)).bitmask() | (v.ge(u8x32.splat(9)).bitmask() & v.le(u8x32.splat(13)).bitmask())
}
// Accumulate locally (at most d.len() starts or breaks) and saturate on
// merge. Stop before a high byte so the normal decoder sees the whole lead.
fn ascii_prefix(mut c: Vec[i64], d: Bytes) -> i64 {
    var i = 0
    var prev = c[5]
    var lines = 0
    var starts = 0
    while i+64 <= d.len() {
        let a = u8x32.load(d,i)
        let b = u8x32.load(d,i+32)
        if a.max(b).ge(u8x32.splat(128)).any() { break }
        let spaces = ascii_spaces(a) | (ascii_spaces(b) << 32)
        starts += bits.popcnt((spaces ^ -1) & ((spaces << 1) | (prev ^ 1)))
        prev = ((spaces >> 63) & 1) ^ 1
        lines += a.eq(u8x32.splat(10)).count_ones()+b.eq(u8x32.splat(10)).count_ones()
        i += 64
    }
    c[0] = width.sat_add(c[0],lines)
    c[1] = width.sat_add(c[1],starts)
    c[5] = prev
    i
}
pub fn scan(mut c: Vec[i64], d: Bytes, want: i64) {
    let n = d.len()
    c[3] = width.sat_add(c[3],n)
    var w = want
    if c[11] == 0 && (w & 4) != 0 { c[2] = width.sat_add(c[2],n); w -= 4 }
    if (w & 22) == 0 {
        if lines_only(w) { c[0] = width.sat_add(c[0],max_line.count_newlines(d)) }
        return
    }
    var i = 0
    if (w & 23) == 3 && c[7] == 0 { i = ascii_prefix(mut c,d) }
    if (w & 23) == 4 && c[7] == 0 { i = chars_prefix(mut c,d) }
    while i+64 <= n {
        var consumed = 0
        if c[7] == 0 { consumed = block(mut c,d,i,w) }
        if consumed > 0 { i += consumed }
        else {
            let stop = i+64
            while i < stop { step(mut c,d[i],w); i += 1 }
            while i < n && c[7] != 0 { step(mut c,d[i],w); i += 1 }
        }
    }
    while i < n { step(mut c,d[i],w); i += 1 }
}
