use std.bits
use std.simd.{u8x32}
use count.width
use count.words

pub fn count_newlines(d: Bytes) -> i64 { d.count_byte(10) }
fn printable(v: u8x32) -> i64 {
    v.ge(u8x32.splat(32)).bitmask() & v.lt(u8x32.splat(127)).bitmask()
}
fn ends(v: u8x32) -> i64 {
    v.eq(u8x32.splat(10)).bitmask() | v.eq(u8x32.splat(12)).bitmask() | v.eq(u8x32.splat(13)).bitmask()
}
// Consume masks in byte order; only tabs and line ends require serial work.
fn advance_tabs(mut c: Vec[i64], w1: i64, w2: i64, endmask: i64, tabs: i64) {
    var events = endmask | tabs
    var rest = -1
    var pos = c[6]
    while events != 0 {
        let bit = 1 << bits.ctz(events)
        let prefix = (0x7fffffffffffffff >> (63-bits.ctz(events))) & rest
        pos = width.sat_add(pos,bits.popcnt(w1 & prefix)+2*bits.popcnt(w2 & prefix))
        if (bit & tabs) != 0 {
            pos = width.sat_add(pos,8-(pos & 7))
        } else {
            c[4] = width.larger(c[4],pos)
            pos = 0
        }
        rest = rest ^ (prefix | bit)
        events = events ^ bit
    }
    c[6] = width.sat_add(pos,bits.popcnt(w1 & rest)+2*bits.popcnt(w2 & rest))
}
// Overlap loads so that each lane sees the next three bytes. Only lead
// lanes matter. Combine predicates before the expensive ARM mask reduction.
// Low 32 bits: width two. High 32: ideographic space (also width two).
fn wide32(d: Bytes, i: i64, x: u8x32) -> i64 {
    let y = u8x32.load(d,i+1)
    let z = u8x32.load(d,i+2)
    let t = u8x32.load(d,i+3)
    let jp = x.eq(u8x32.splat(227)).bitmask()
    let first = y.eq(u8x32.splat(128)).bitmask()
    // Both continuations are >= 128 on a validated E3 lead.
    let space = jp & y.max(z).eq(u8x32.splat(128)).bitmask()
    // U+3000..3029, 3041..3096, 30C0..30FF and 3280..9FFF.
    let punct = first & z.lt(u8x32.splat(170)).bitmask()
    let hira = y.eq(u8x32.splat(129)).bitmask() & z.gt(u8x32.splat(128)).bitmask()
    let kana = y.eq(u8x32.splat(130)).bitmask() & z.lt(u8x32.splat(151)).bitmask()
    let kana_cjk = jp & (punct | hira | kana | y.eq(u8x32.splat(131)).bitmask() | y.ge(u8x32.splat(138)).bitmask())
    let han = x.ge(u8x32.splat(228)).bitmask() & x.lt(u8x32.splat(234)).bitmask()
    // Emoticons U+1F600..1F64F.
    let page = x.eq(u8x32.splat(240)).bitmask() & y.eq(u8x32.splat(159)).bitmask()
    let emoji = page & (z.eq(u8x32.splat(152)).bitmask() | (z.eq(u8x32.splat(153)).bitmask() & t.lt(u8x32.splat(144)).bitmask()))
    (space << 32) | kana_cjk | han | emoji
}
fn latin(x: u8x32) -> i64 {
    x.ge(u8x32.splat(195)).bitmask() & x.lt(u8x32.splat(204)).bitmask()
}
// Called only on complete validated spans. Resolve width at lead lanes,
// and expand each space across all its continuation lanes for word counting.
pub fn resolve_hard_max_line64(mut c: Vec[i64], d: Bytes, at: i64, a: u8x32, b: u8x32, hard: i64, want_width: bool) -> i64 {
    var pending = hard
    var wide_spaces = 0
    var w1 = 0
    var w2 = 0
    if want_width && hard != 0 && at+67 <= d.len() {
        w1 = latin(a) | (latin(b) << 32) // U+00C0..02FF
        let lo = wide32(d,at,a)
        let hi = wide32(d,at+32,b)
        w2 = (lo & 4294967295) | (hi << 32)
        let space = ((lo >> 32) & 4294967295) | (hi & 0xffffffff00000000)
        wide_spaces = space | (space << 1) | (space << 2)
        pending = hard & ((w1 | w2) ^ -1)
    }
    while pending != 0 {
        let k = bits.ctz(pending)
        let bit = 1 << k
        let i = at+k
        let x = d[i]
        var cp = ((x & 31) << 6) | (d[i+1] & 63)
        var mask = 3
        if x >= 224 {
            cp = ((cp & 1023) << 6) | (d[i+2] & 63)
            mask = 7
            if x >= 240 {
                cp = ((cp & 32767) << 6) | (d[i+3] & 63)
                mask = 15
            }
        }
        if words.is_word_space(cp) { wide_spaces = wide_spaces | (mask << k) }
        if want_width {
            let cw = width.fast_utf8_width(cp)
            if cw == 1 { w1 = w1 | bit }
            if cw == 2 { w2 = w2 | bit }
        }
        pending = pending ^ bit
    }
    if want_width {
        w1 = w1 | words.mask64_of(printable(a),printable(b))
        let tabs = words.mask64_of(a.eq(u8x32.splat(9)).bitmask(),b.eq(u8x32.splat(9)).bitmask())
        advance_tabs(mut c,w1,w2,words.mask64_of(ends(a),ends(b)),tabs)
    }
    wide_spaces
}
