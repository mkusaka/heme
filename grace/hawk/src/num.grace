use std.str
use decimal

// Grace exposes strtod bits, but no inverse bit cast. Preserve every binary
// digit by scaling to an integer significand and writing a hexadecimal float.
pub fn hex(n: i64) -> str {
    var x = n
    var s = ""
    while true {
        let d = x & 15
        s = str.slice("0123456789abcdef", d, d + 1) + s
        x = x >> 4
        if x == 0 {
            break
        }
    }
    s
}

pub fn repr(x: f64) -> str {
    let quick = str.from_f64(x, 0 - 1)
    if str.parse_f64_or(quick, 0.0) == x || !(x == x) {
        return quick
    }
    if x < 0.0 {
        return "-" + repr(0.0 - x)
    }
    if x >= 1.0 && x < 1.0e38 {
        return str.from_f64(x, 15)
    }
    var f = x
    var e = 0
    while f < 4503599627370496.0 {
        f = f * 2.0
        e -= 1
    }
    while f >= 9007199254740992.0 {
        f = f / 2.0
        e += 1
    }
    "0x" + hex(f as i64) + "p" + str.from_i64(e)
}

pub fn bits(x: f64) -> i64 {
    str.parse_f64_bits(repr(x))
}

pub fn finite(x: f64) -> bool {
    x < 1.0e309 && x > (0.0 - 1.0e309)
}

pub fn trunc(x: f64) -> i64 {
    if !(x == x) {
        return 0
    }
    if x >= 9223372036854775808.0 {
        return 9223372036854775807
    }
    if x < (0.0 - 9223372036854775808.0) {
        return 1 << 63
    }
    x as i64
}

pub fn wrap(x: f64, unsigned: bool) -> i64 {
    if !finite(x) {
        return 0
    }
    if x >= 18446744073709551616.0 {
        if unsigned {
            return 0 - 1
        }
        return 9223372036854775807
    }
    if x >= 9223372036854775808.0 {
        return (1 << 63) | ((x - 9223372036854775808.0) as i64)
    }
    if unsigned && x < (0.0 - 9223372036854775808.0) {
        return 0
    }
    trunc(x)
}

// Binary long division avoids losing low bits for a quotient larger than 2^53.
pub fn awk_mod(x: f64, y: f64) -> f64 {
    if !finite(x) || !(y == y) || y == 0.0 {
        return str.parse_f64_or("nan", 0.0)
    }
    if !finite(y) || x == 0.0 {
        return x
    }
    var a = x
    var b = y
    if a < 0.0 {
        a = 0.0 - a
    }
    if b < 0.0 {
        b = 0.0 - b
    }
    if a < b {
        return x
    }
    var n = 0
    while b * 2.0 <= a {
        b = b * 2.0
        n += 1
    }
    while n >= 0 {
        if a >= b {
            a = a - b
        }
        b = b / 2.0
        n -= 1
    }
    if x < 0.0 {
        return a * (0.0 - 1.0)
    }
    a
}

fn hexfloat(word: i64, p: i64, alt: bool) -> str {
    var e = (word >> 52) - 1023
    var mant = word & 4503599627370495
    if e == (0 - 1023) {
        e = 0 - 1022
        if mant == 0 {
            e = 0
        }
    } else {
        mant += 4503599627370496
    }
    if p >= 0 && p < 13 {
        let unit = 1 << ((13 - p) * 4)
        let rem = mant % unit
        mant -= rem
        if rem > unit / 2 || (rem == unit / 2 && (mant / unit) % 2 == 1) {
            mant += unit
        }
        if mant == 9007199254740992 {
            mant = mant / 2
            e += 1
        }
    }
    let h = str.pad_left(hex(mant), 14, "0")
    var tail = str.slice(h, 1, 14)
    if p < 0 {
        while str.ends_with(tail, "0") {
            tail = str.slice(tail, 0, str.len(tail) - 1)
        }
    } else {
        tail = str.pad_right(str.slice(tail, 0, p), p, "0")
    }
    if tail != "" || alt {
        tail = "." + tail
    }
    var sep = "p"
    if e >= 0 {
        sep = "p+"
    }
    "0x" + str.slice(h, 0, 1) + tail + sep + str.from_i64(e)
}

fn rounded(d: str, keep: i64) -> str {
    let n = str.len(d)
    if keep < 0 {
        return "0"
    }
    if keep >= n {
        return str.pad_right(d, keep, "0")
    }
    let cut = str.byte_at(d, keep)
    var up = cut > 53
    if cut == 53 {
        up = keep > 0 && (str.byte_at(d, keep - 1) & 1) == 1
        for i in keep + 1..n {
            if str.byte_at(d, i) != 48 {
                up = true
                break
            }
        }
    }
    if !up {
        if keep == 0 {
            return "0"
        }
        return str.slice(d, 0, keep)
    }
    var k = keep
    while k > 0 && str.byte_at(d, k - 1) == 57 {
        k -= 1
    }
    if k == 0 {
        return "1" + str.repeat("0", keep)
    }
    str.slice(d, 0, k - 1) + str.from_byte(str.byte_at(d, k - 1) + 1) + str.repeat("0", keep - k)
}

fn point(d: str, places: i64, alt: bool, trim: bool) -> str {
    let full = str.pad_left(d, places + 1, "0")
    let k = str.len(full) - places
    var frac = str.slice(full, k, str.len(full))
    if trim && !alt {
        while str.ends_with(frac, "0") {
            frac = str.slice(frac, 0, str.len(frac) - 1)
        }
    }
    if alt || frac != "" {
        frac = "." + frac
    }
    str.slice(full, 0, k) + frac
}

fn body(word: i64, m: str, prec: i64, alt: bool) -> str {
    if word > 9218868437227405312 {
        return "nan"
    }
    if word == 9218868437227405312 {
        return "inf"
    }
    if m == "a" {
        return hexfloat(word, prec, alt)
    }
    var p = prec
    if p < 0 {
        p = 6
    }
    if p > 1000000 {
        p = 6
    }
    var scale = 0
    let d = decimal.expand(word, mut scale)
    var e = str.len(d) - scale - 1
    if m == "f" {
        return point(rounded(d, e + 1 + p), p, alt, false)
    }
    if m == "g" && p == 0 {
        p = 1
    }
    if m == "e" {
        p += 1
    }
    var digits = rounded(d, p)
    if str.len(digits) > p {
        e += 1
        digits = str.slice(digits, 0, p)
    }
    if m == "g" && e >= (0 - 4) && e < p {
        return point(digits, p - e - 1, alt, true)
    }
    var sign = "+"
    if e < 0 {
        sign = "-"
        e = 0 - e
    }
    point(digits, p - 1, alt, m == "g") + "e" + sign + str.pad_left(str.from_i64(e), 2, "0")
}

pub fn real(x: f64, mode: str, p: i64, alt: bool) -> str {
    let w = bits(x)
    var s = body(w & 9223372036854775807, str.to_lower(mode), p, alt)
    if mode == str.to_upper(mode) {
        s = str.to_upper(s)
    }
    if w < 0 {
        return "-" + s
    }
    s
}
