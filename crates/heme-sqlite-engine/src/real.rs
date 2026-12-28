use crate::*;
use std::fmt::Write as _;

// SQLite's %!.17g is neither 15-digit printf nor shortest-roundtrip.
// First round a binary binade to an 18/19-digit decimal, *then* round to 17
// digits. An extra decimal guard digit changes the last place even for 1/3.
//
// Cache only every 24th power. For j = -13..14 the two limbs are the top
// 128 bits of 10^(24*j), normalized, rounded down. Multiplying by 5^r and
// renormalizing recovers the high word for every intervening exponent.
// Domain: [-305,341], including all the binary64 subnormals.
pub const SCALE_HI: [u64; 28] = [
    0xbc807527ed3e12bc,
    0x9becce62836ac577,
    0x80fa687f881c7f8e,
    0xd5605fcdcf32e1d6,
    0xb080392cc4349dec,
    0x91ff83775423cc06,
    0xf18899b1bc3f8ca1,
    0xc7caba6e7c5382c8,
    0xa54394fe1eedb8fe,
    0x88b402f7fd75539b,
    0xe2280b6c20dd5232,
    0xbb127c53b17ec159,
    0x9abe14cd44753b52,
    0x8000000000000000,
    0xd3c21bcecceda100,
    0xaf298d050e4395d6,
    0x90e40fbeea1d3a4a,
    0xefb3ab16c59b14a2,
    0xc646d63501a1511d,
    0xa402b9c5a8d3a6e7,
    0x87aa9aff79042286,
    0xe070f78d3927556a,
    0xb9a74a0637ce2ee1,
    0x9991a6f3d6bf1765,
    0xfe0efb53d30dd4d7,
    0xd226fc195c6a2f8c,
    0xadd57a27d29339f6,
    0x8fcac257558ee4e6,
];

pub const SCALE_LO: [u64; 28] = [
    0xc605083704f5ecf2,
    0x4ee367f9430aec32,
    0x7ce66634bc9d0b99,
    0xfb1e4a9a90880a64,
    0xbd8d794d96aacfb3,
    0x7b6306a34627ddcf,
    0xdc44e6c3cb279ac1,
    0xfe64a52ee96b8fc0,
    0xc2974eb4ee658828,
    0x11dbcb0218ebb414,
    0x25c6da63c38de1b0,
    0x5560c018580d5d52,
    0xc4926a9672793542,
    0x0000000000000000,
    0x0000000000000000,
    0x9670b12b7f410000,
    0xbc8955e946fe31cd,
    0xc5cfe94ef3ea101e,
    0xb281e1fd541501b8,
    0x5f16206c9c6209a6,
    0x90fb44d2f05d0842,
    0x85bbe253f47b1417,
    0x6d953e2bd7173692,
    0xacca6da1e0a8ef29,
    0xed238cd383aa0110,
    0x73832eec6fff3111,
    0x79c5db9af1f9b563,
    0x213a4f0aa5e8a7b1,
];

pub const FIVE: [u64; 24] = [
    1,
    5,
    25,
    125,
    625,
    3125,
    15625,
    78125,
    390625,
    1953125,
    9765625,
    48828125,
    244140625,
    1220703125,
    6103515625,
    30517578125,
    152587890625,
    762939453125,
    3814697265625,
    19073486328125,
    95367431640625,
    476837158203125,
    2384185791015625,
    11920928955078125,
];

#[inline]
pub fn log2_ten(p: i64) -> i64 {
    p.wrapping_mul(1741647) >> 19i64
}

/// Intentional modular arithmetic: carry the low limb into the high one.
pub fn high_ten(p: i64) -> u64 {
    let index = (p.wrapping_add(312) / 24) as u64;
    let base: i64 = (index as i64).wrapping_mul(24).wrapping_sub(312);
    if p == base {
        return SCALE_HI[index as usize];
    }
    let r: i64 = p.wrapping_sub(base);
    let factor = FIVE[r as u64 as usize];
    let shift = log2_ten(p).wrapping_sub(log2_ten(base)).wrapping_sub(r) as u64;
    let hi = SCALE_HI[index as usize];
    let lower: u64 = hi.wrapping_mul(factor);
    let mid: u64 = lower.wrapping_add(mul_hi(SCALE_LO[index as usize], factor));
    let top: u64 = mul_hi(hi, factor).wrapping_add(if mid < lower { 1 } else { 0 });
    top.wrapping_shl(64u64.wrapping_sub(shift) as u32) | mid.wrapping_shr(shift as u32)
}

pub fn ten(n: u64) -> u64 {
    FIVE[n as usize] << n
}

/// A run may be removed only if the resulting decimal reads back identically.
/// Up to 10^22 both operands are exact, so one native operation suffices.
pub fn reads_as(m: u64, e: i64, x: f64) -> bool {
    if e >= 0 && e <= 22 {
        return m as f64 * FIVE[e as u64 as usize] as f64 * (1u64 << e as u64) as f64 == x;
    }
    if e < 0 && e >= -22 {
        let k = (0 - e) as u64;
        let scale = FIVE[k as usize] as f64 * (1u64 << k) as f64;
        return m as f64 / scale == x;
    }
    let mut text = Str::new();
    let _ = write!(text, "{m}e{e}");
    parse_f64_opt(&text) == Some(x)
}

/// Positive rounding positions count significant digits; nonpositive positions
/// select a fixed number of places after the decimal point.
pub fn decimal_parts(x: f64, round: i64, limit: u64) -> (u64, i64) {
    if x == 0.0 {
        return (0, 0);
    }
    let bits = x.to_bits();
    let biased: u64 = bits >> 52;
    let fraction: u64 = bits & 0x000f_ffff_ffff_ffff;
    let sig: u64 = if biased == 0 {
        fraction
    } else {
        fraction | 0x0010_0000_0000_0000
    };
    let zeros = sig.leading_zeros() as u64;
    let power: i64 = (if biased == 0 { 1 } else { biased as i64 }) - 1012 - zeros as i64;
    // Short scientific conversions truncate with three guard digits. At full
    // precision SQLite rounds the intermediate decimal before the final cut.
    let places = if round > 0 && round < 15 {
        round + 2
    } else {
        17
    };
    let scale = places - ((power * 315653) >> 20);
    let shift = (61 - power - log2_ten(scale)) as u64;
    let guard = mul_hi(sig << zeros, high_ten(scale)) >> shift;
    let digits = if places == 17 {
        (guard >> 1) + (guard & 1)
    } else {
        guard >> 1
    };
    let width = decimal_len(digits);
    let point = width as i64 - scale;
    let keep = if round > 0 { round } else { point - round };
    if keep < 0 {
        return (0, 0);
    }
    let count = (keep as u64).min(limit);
    if count >= width {
        return (digits, 0 - scale);
    }
    if count == 17 {
        let head = digits / ten(width - 16);
        if head % 100 == 99 {
            let rounded: u64 = head / 100 + 1;
            if reads_as(rounded, point - 14, x) {
                return (rounded, point - 14);
            }
        } else if scale <= 0 || head % 1000 == 0 {
            let prefix: u64 = head / 1000;
            if reads_as(prefix, point - 13, x) {
                return (prefix, point - 13);
            }
        }
    }
    let unit = ten(width - count);
    let rounded = (digits + unit / 2) / unit;
    if rounded == 0 {
        return (0, 0);
    }
    (rounded, point - count as i64)
}

pub fn fraction_digits(part: u64, width: u64, out: &mut Bytes) {
    out.push_byte(b'.');
    if part == 0 {
        out.push_byte(b'0');
        return;
    }
    let count = decimal_len(part);
    for _ in count..width {
        out.push_byte(b'0');
    }
    push_u64_text(out, part);
}

/// Format a REAL in-place, including the decimal point on integral REALs.
pub fn fmt_real(x: f64, out: &mut Bytes) {
    if x.is_nan() {
        return;
    }
    if x < 0.0 {
        out.push_byte(b'-');
    }
    let mag = x.abs();
    if mag == f64::INFINITY {
        out.push_bytes("Inf".as_bytes());
        return;
    }
    if mag < 1.0e15 && mag.trunc() == mag {
        push_u64_text(out, mag as u64);
        out.push_bytes(".0".as_bytes());
        return;
    }
    let (mantissa, exp) = decimal_parts(mag, 17, 17);
    let mut m = mantissa;
    let mut e = exp;
    while m > 0 && m % 10 == 0 {
        m /= 10;
        e += 1;
    }
    let n = decimal_len(m);
    let power: i64 = e + n as i64 - 1;
    if power < -4 || power >= 17 {
        let div = ten(n - 1);
        push_u64_text(out, m / div);
        fraction_digits(m % div, n - 1, out);
        let abs: u64 = if power < 0 {
            (0 - power) as u64
        } else {
            power as u64
        };
        out.push_bytes((if power < 0 { "e-" } else { "e+" }).as_bytes());
        if abs < 10 {
            out.push_byte(b'0');
        }
        push_u64_text(out, abs);
    } else if e >= 0 {
        push_u64_text(out, m * ten(e as u64));
        out.push_bytes(".0".as_bytes());
    } else if power < 0 {
        out.push_byte(b'0');
        fraction_digits(m, (0 - e) as u64, out);
    } else {
        let width = (0 - e) as u64;
        let divisor = ten(width);
        push_u64_text(out, m / divisor);
        fraction_digits(m % divisor, width, out);
    }
}

/// Format a REAL as a finite SQL/JSON literal, spelling infinities as
/// `9.0e+999` / `-9.0e+999` to match SQLite's `quote()` and `jsonAppendValue`.
pub fn fmt_real_literal(x: f64, out: &mut Bytes) {
    if x.is_infinite() {
        out.push_bytes((if x < 0.0 { "-9.0e+999" } else { "9.0e+999" }).as_bytes());
        return;
    }
    fmt_real(x, out);
}
