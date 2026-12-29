use std.sys
use std.hint
use std.sort
use std.math
use std.collections.{StrMap}
use std.simd.{u8x32}
use std.str
// Base 2^32: discard high cross-product bits before adding the carry.
fn next(x: i64) -> i64 {
    let lo = x & 4294967295
    let hi = (x >> 32) & 4294967295
    let p = lo * 1284865837 + 4150755663
    let q = (p >> 32) + (hi * 1284865837 & 4294967295) + (lo * 1481765933 & 4294967295) + 335903614
    (q << 32) | (p & 4294967295)
}
fn decimal(x: i64) -> str {
    if x >= 0 { return str.from_i64(x) }
    let h = (x >> 1) & 9223372036854775807
    str.from_i64(h / 5) + str.from_i64((h % 5) * 2 + (x & 1))
}

// Addition modulo 2^64 without overflowing either signed partial sum.
fn wrap(a: i64, b: i64) -> i64 {
    let low = (a & 4294967295) + (b & 4294967295)
    let high = (a >> 32) + (b >> 32) + (low >> 32)
    (high << 32) | (low & 4294967295)
}

@noinline
fn count_iter(a: Bytes, b: i64) -> i64 {
    var n = 0
    var i = 0
    while i + 32 <= a.len() {
        n += u8x32.load(a, i).eq(u8x32.splat(b)).count_ones()
        i += 32
    }
    while i < a.len() {
        if a[i] == b { n += 1 }
        i += 1
    }
    n
}
@noinline
fn count_plain(a: Bytes, b: i64) -> i64 {
    var n = 0
    for i in 0..a.len() { if a[i] == b { n += 1 } }
    n
}

@noinline
fn count_better(a: Bytes, b: i64) -> i64 {
    a.count_byte(b)
}

@noinline
fn copy_plain(mut d: Bytes, a: Bytes, n: i64, k: i64) -> i64 {
    var i = 0
    while i < n { d[i] = a[i]; i += 1 }
    d[k]
}

@noinline
fn copy_better(mut d: Bytes, a: Bytes, n: i64, k: i64) -> i64 {
    d.copy_from(0, a, 0, n)
    d[k]
}

@noinline
fn sum_plain(a: Vec[i64]) -> i64 {
    var s = 0
    for i in 0..a.len() { s += a[i] }
    s
}

@noinline
fn sum_better(a: Vec[i64]) -> i64 {
    var s = 0
    for x in a { s += x }
    s
}

@noinline
fn dot_plain(a: Vec[i64], b: Vec[i64]) -> i64 {
    var s = 0
    for i in 0..a.len() { s = wrap(s, a[i] * b[i]) }
    s
}

// 40-bit by 17-bit products fit; defer the low-word carry until the end.
@noinline
fn dot_better(a: Vec[i64], b: Vec[i64]) -> i64 {
    var lo = 0
    var hi = 0
    for i in 0..a.len() {
        let p = a[i] * b[i]
        lo += p & 4294967295
        hi += p >> 32
    }
    ((hi + (lo >> 32)) << 32) | (lo & 4294967295)
}

@noinline
fn largest_plain(a: Vec[i64]) -> i64 {
    var m = 0
    for i in 0..a.len() { if a[i] > m { m = a[i] } }
    m
}

@noinline
fn largest_better(a: Vec[i64]) -> i64 {
    var m = 0
    for x in a { m = math.max(m, x) }
    m
}

@noinline
fn sorted_plain(a: Vec[i64]) -> i64 {
    var i = 1
    while i < a.len() {
        if a[i - 1] > a[i] { return 0 }
        i += 1
    }
    1
}

@noinline
fn sorted_better(a: Vec[i64]) -> i64 {
    if sort.is_sorted(a) { return 1 }
    0
}

@noinline
fn find_loop_plain(a: Bytes, b: i64) -> i64 {
    for i in 0..a.len() { if a[i] == b { return i } }
    a.len()
}

@noinline
fn find_loop_better(a: Bytes, b: i64) -> i64 {
    let i = a.find_byte(b, 0)
    if i < 0 { return a.len() }
    i
}

@noinline
fn load4_plain(a: Bytes) -> i64 {
    var s = 0
    var i = 0
    while i + 4 <= a.len() {
        s += a[i] + (a[i + 1] << 8) + (a[i + 2] << 16) + (a[i + 3] << 24)
        i += 4
    }
    s
}

@noinline
fn load4_better(a: Bytes) -> i64 {
    var s = 0
    var i = 0
    while i + 4 <= a.len() {
        s += a.read_u32_le(i)
        i += 4
    }
    s
}

// Compare offsets as signed numbers; flipping bit 63 gives the stored keys.
@noinline
fn keys_plain(a: Vec[i64], mut out: Vec[i64]) -> i64 {
    let sign = 1 << 63
    var low = 9223372036854775807
    var high = sign
    for i in 0..a.len() {
        let mag = (a[i] >> 8) * 20000
        var k = mag
        if a[i] % 2 == 1 { k = 0 - mag }
        out[i] = k ^ sign
        if k < low { low = k }
        if k > high { high = k }
    }
    low ^ high
}

@noinline
fn keys_better(a: Vec[i64], mut out: Vec[i64]) -> i64 {
    let sign = 1 << 63
    var low = 9223372036854775807
    var high = sign
    for i in 0..a.len() {
        let mag = (a[i] >> 8) * 20000
        let k = mag * (1 - 2 * (a[i] & 1))
        out[i] = k ^ sign
        low = math.min(low, k)
        high = math.max(high, k)
    }
    low ^ high
}

@noinline
fn push_plain(n: i64) -> Vec[i64] {
    var v: Vec[i64] = Vec.new()
    for i in 0..n { v.push(i) }
    v
}

@noinline
fn push_better(n: i64) -> Vec[i64] {
    var v: Vec[i64] = Vec.with_capacity(n)
    for i in 0..n { v.push(i) }
    v
}

@noinline
fn groups_plain(n: i64) -> Vec[u32] {
    var v: Vec[u32] = Vec.new()
    for g in 0..n {
        v.reserve(100)
        for i in 0..100 { v.push(g + i) }
    }
    v
}

@noinline
fn groups_better(n: i64) -> Vec[u32] {
    var v: Vec[u32] = Vec.with_capacity(n * 100)
    for g in 0..n {
        
        for i in 0..100 { v.push(g + i) }
    }
    v
}

@noinline
fn short_texts_plain(t: Bytes) -> StrVec {
    var v = StrVec.new()
    var i = 0
    while i + 8 <= t.len() {
        v.push(t.slice_str(i, 8))
        i += 8
    }
    v
}

@noinline
fn short_texts_better(t: Bytes) -> StrVec {
    var v = StrVec.with_capacity(t.len() / 8)
    var i = 0
    while i + 8 <= t.len() {
        v.push(t.slice_str(i, 8))
        i += 8
    }
    v
}

@noinline
fn lines_plain(n: i64) -> i64 {
    var v = Bytes.new()
    for i in 0..n {
        v.push_str("key")
        v.push_str(str.from_i64(i))
        v.push_byte(61)
        v.push_str(str.from_i64(i * 7))
        v.push_byte(10)
    }
    v.len()
}

@noinline
fn lines_better(n: i64) -> i64 {
    var v = StringBuilder.new()
    for i in 0..n {
        v.push_str("key")
        v.push_i64(i)
        v.push_byte(61)
        v.push_i64(i * 7)
        v.push_byte(10)
    }
    v.len()
}

@noinline
fn words_plain(t: Bytes) -> i64 {
    var m = StrMap.new()
    var i = 0
    while i + 3 <= t.len() {
        let w = t.slice_str(i, 3)
        let n = m.get_or(w, 0)
        m.insert(w, n + 1)
        i += 3
    }
    m.len()
}

@noinline
fn words_better(t: Bytes) -> i64 {
    var m = StrMap.with_capacity(4096)
    var i = 0
    while i + 3 <= t.len() {
        let w = t.slice_str(i, 3)
        let n = m.get_or(w, 0)
        m.insert(w, n + 1)
        i += 3
    }
    m.len()
}

@noinline
fn sort_numbers_plain(a: Vec[i64]) -> i64 {
    var c: Vec[i64] = Vec.with_capacity(a.len())
    for i in 0..a.len() { c.push(a[i]) }
    sort.asc(c)
    c[c.len() / 2]
}

@noinline
fn sort_numbers_better(a: Vec[i64]) -> i64 {
    var c: Vec[i64] = Vec.with_capacity(a.len())
    for x in a { c.push(x) }
    sort.asc(c)
    c[c.len() / 2]
}

@noinline
fn chars_plain(t: Bytes) -> i64 {
    var n = 0
    var i = 0
    while i < t.len() {
        var c = t[i]
        i += 1
        var more = 0
        if c >= 240 { more = 3; c = c & 7 } else if c >= 224 { more = 2; c = c & 15 } else if c >= 192 { more = 1; c = c & 31 }
        while more > 0 {
            c = (c << 6) | (t[i] & 63)
            i += 1
            more -= 1
        }
        if c > 127 { n += 1 }
    }
    n
}

@noinline
fn chars_better(t: Bytes) -> i64 {
    var n = 0
    var i = 0
    while i + 32 <= t.len() {
        n += u8x32.load(t, i).ge(u8x32.splat(192)).count_ones()
        i += 32
    }
    while i < t.len() {
        if t[i] >= 192 { n += 1 }
        i += 1
    }
    n
}

struct Wide { pub x0: i64, pub x1: i64, pub x2: i64, pub x3: i64, pub x4: i64, pub x5: i64, pub x6: i64, pub x7: i64, pub x8: i64, pub x9: i64, pub x10: i64, pub x11: i64, pub x12: i64, pub x13: i64, pub x14: i64, pub x15: i64, pub x16: i64, pub x17: i64, pub x18: i64, pub x19: i64, pub x20: i64, pub x21: i64, pub x22: i64, pub x23: i64, pub x24: i64, pub x25: i64, pub x26: i64, pub x27: i64, pub x28: i64, pub x29: i64, pub x30: i64, pub x31: i64 }
@noinline
fn recurse(w: Wide, d: i64) -> i64 {
    if d == 0 { return w.x3 }
    let r = recurse(w, d - 1)
    let j = d % 32
    if j == 0 { return r ^ w.x0 }
    if j == 1 { return r ^ w.x1 }
    if j == 2 { return r ^ w.x2 }
    if j == 3 { return r ^ w.x3 }
    if j == 4 { return r ^ w.x4 }
    if j == 5 { return r ^ w.x5 }
    if j == 6 { return r ^ w.x6 }
    if j == 7 { return r ^ w.x7 }
    if j == 8 { return r ^ w.x8 }
    if j == 9 { return r ^ w.x9 }
    if j == 10 { return r ^ w.x10 }
    if j == 11 { return r ^ w.x11 }
    if j == 12 { return r ^ w.x12 }
    if j == 13 { return r ^ w.x13 }
    if j == 14 { return r ^ w.x14 }
    if j == 15 { return r ^ w.x15 }
    if j == 16 { return r ^ w.x16 }
    if j == 17 { return r ^ w.x17 }
    if j == 18 { return r ^ w.x18 }
    if j == 19 { return r ^ w.x19 }
    if j == 20 { return r ^ w.x20 }
    if j == 21 { return r ^ w.x21 }
    if j == 22 { return r ^ w.x22 }
    if j == 23 { return r ^ w.x23 }
    if j == 24 { return r ^ w.x24 }
    if j == 25 { return r ^ w.x25 }
    if j == 26 { return r ^ w.x26 }
    if j == 27 { return r ^ w.x27 }
    if j == 28 { return r ^ w.x28 }
    if j == 29 { return r ^ w.x29 }
    if j == 30 { return r ^ w.x30 }
    r ^ w.x31
}
@noinline
fn borrowed(w: Vec[i64], d: i64) -> i64 {
    if d == 0 { return w[3] }
    borrowed(w, d - 1) ^ w[d % 32]
}
fn wide_plain(w: Wide) -> i64 {
    var s = 0
    for i in 0..1000 { s += recurse(w, 20 + i % 2) }
    s
}
fn wide_better(w: Vec[i64]) -> i64 {
    var s = 0
    for i in 0..1000 { s += borrowed(w, 20 + i % 2) }
    s
}
fn main() -> i64 {
    let name = sys.arg(1)
    let runs = str.parse_i64_or(sys.arg(2), -1)
    if runs < 0 { return 1 }
    let size = hint.black_box(1048576)
    let wordsN = hint.black_box(131072)
    var data = Bytes.with_capacity(size)
    var x = hint.black_box(1)
    for i in 0..size {
        x = next(x)
        data.push(97 + ((x >> 60) & 15))
    }
    var nums: Vec[i64] = Vec.with_capacity(wordsN)
    for i in 0..wordsN {
        x = next(x)
        nums.push((x >> 24) & 1099511627775)
    }
    var asc: Vec[i64] = Vec.with_capacity(wordsN)
    for i in 0..wordsN { asc.push(i) }
    let text = Bytes.from_str(data.to_str())
    let wideText = Bytes.from_str(str.repeat("héllo wörld 日本語 ", hint.black_box(40000)))
    var dst = Bytes.zeroed(size)
    var output: Vec[i64] = Vec.zeroed(wordsN)
    let seven = hint.black_box(7)
    var slots: Vec[i64] = Vec.new()
    for i in 0..32 { slots.push(seven) }
    let wide = Wide { x0: seven, x1: seven, x2: seven, x3: seven, x4: seven, x5: seven, x6: seven, x7: seven, x8: seven, x9: seven, x10: seven, x11: seven, x12: seven, x13: seven, x14: seven, x15: seven, x16: seven, x17: seven, x18: seven, x19: seven, x20: seven, x21: seven, x22: seven, x23: seven, x24: seven, x25: seven, x26: seven, x27: seven, x28: seven, x29: seven, x30: seven, x31: seven }
    var total = 0
    for r in 0..runs {
        let k = hint.black_box(r)
        let b = 97 + k % 16
        var g = 0
        if str.eq(name, "count.iter") { g = count_iter(data, b) } else
        if str.eq(name, "count.plain") { g = count_plain(data, b) } else
        if str.eq(name, "count.better") { g = count_better(data, b) } else
        if str.eq(name, "copy.plain") { g = copy_plain(dst, data, size, k) } else
        if str.eq(name, "copy.better") { g = copy_better(dst, data, size, k) } else
        if str.eq(name, "sum.plain") { g = sum_plain(nums) } else
        if str.eq(name, "sum.better") { g = sum_better(nums) } else
        if str.eq(name, "dot.plain") { g = dot_plain(nums, asc) } else
        if str.eq(name, "dot.better") { g = dot_better(nums, asc) } else
        if str.eq(name, "largest.plain") { g = largest_plain(nums) } else
        if str.eq(name, "largest.better") { g = largest_better(nums) } else
        if str.eq(name, "sorted.plain") { g = sorted_plain(asc) } else
        if str.eq(name, "sorted.better") { g = sorted_better(asc) } else
        if str.eq(name, "find_loop.plain") { g = find_loop_plain(data, hint.black_box(1)) } else
        if str.eq(name, "find_loop.better") { g = find_loop_better(data, hint.black_box(1)) } else
        if str.eq(name, "load4.plain") { g = load4_plain(data) } else
        if str.eq(name, "load4.better") { g = load4_better(data) } else
        if str.eq(name, "keys.plain") { g = keys_plain(nums, output) } else
        if str.eq(name, "keys.better") { g = keys_better(nums, output) } else
        if str.eq(name, "push.plain") { g = push_plain(wordsN).len() } else
        if str.eq(name, "push.better") { g = push_better(wordsN).len() } else
        if str.eq(name, "groups.plain") { g = groups_plain(hint.black_box(1300)).len() } else
        if str.eq(name, "groups.better") { g = groups_better(hint.black_box(1300)).len() } else
        if str.eq(name, "short_texts.plain") { g = short_texts_plain(text).len() } else
        if str.eq(name, "short_texts.better") { g = short_texts_better(text).len() } else
        if str.eq(name, "lines.plain") { g = lines_plain(hint.black_box(20000)) } else
        if str.eq(name, "lines.better") { g = lines_better(hint.black_box(20000)) } else
        if str.eq(name, "words.plain") { g = words_plain(text) } else
        if str.eq(name, "words.better") { g = words_better(text) } else
        if str.eq(name, "sort_numbers.plain") { g = sort_numbers_plain(nums) } else
        if str.eq(name, "sort_numbers.better") { g = sort_numbers_better(nums) } else
        if str.eq(name, "chars.plain") { g = chars_plain(wideText) } else
        if str.eq(name, "chars.better") { g = chars_better(wideText) } else
        if str.eq(name, "wide.plain") { g = wide_plain(wide) } else
        if str.eq(name, "wide.better") { g = wide_better(slots) } else if !str.eq(name, "none") { return 2 }
        total = wrap(total, hint.black_box(g))
    }
    eprintln(decimal(total))
    0
}
