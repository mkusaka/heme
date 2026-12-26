//! `-g`: GNU sort on x86-64 Linux compares `long double` values, so numbers are
//! rounded once to a 64-bit significand and a 15-bit exponent.
use crate::key::parse8;
use crate::pow5::POW5;
use num_bigint::BigUint;
use std::cmp::Ordering;

const TOP: u64 = 1 << 63;
const MAX_EXP: i64 = 16_383;
const MIN_EXP: i64 = -16_382;
/// Exponent of the smallest subnormal.
const SUBNORMAL: i64 = -16_445;
/// More significant digits than any rounding midpoint has; later ones only break ties.
const KEEP: usize = 16_600;

/// Lexicographic order of the pair is GNU's order: no conversion, then NaN,
/// then numbers. `.0` alone is a valid sort prefix.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct General(pub u64, u64);

const NONE: General = General(0, 0);
const NEG_NAN: General = General(1, 0);
const NAN: General = General(2, 0);
/// Both zeros.
const ZERO: General = General(TOP, 0);

#[inline(always)]
fn pack(neg: bool, field: u64, sig: u64) -> General {
    if sig == 0 {
        return ZERO;
    }
    let (hi, lo) = ((field << 48) | (sig >> 16), sig & 0xFFFF);
    if neg {
        General(hi ^ (TOP - 1), lo ^ 0xFFFF)
    } else {
        General(hi | TOP, lo)
    }
}

fn infinity(neg: bool) -> General {
    pack(neg, 0x7FFF, TOP)
}

/// `sig * 2^(exp - 63)`, plus one unit in the last place when `up`.
#[inline(always)]
fn round(neg: bool, mut exp: i64, mut sig: u64, up: bool) -> General {
    if up {
        match sig.checked_add(1) {
            Some(s) => sig = s,
            None => {
                exp += 1;
                sig = TOP;
            }
        }
    }
    if exp > MAX_EXP {
        infinity(neg)
    } else if exp < MIN_EXP {
        // The largest subnormal can round up into the smallest normal.
        pack(neg, u64::from(sig == TOP), sig)
    } else {
        pack(neg, (exp + MAX_EXP) as u64, sig)
    }
}

/// `value * 2^exp` with `value != 0`; `sticky` marks discarded lower bits.
#[inline(always)]
fn round_u128(neg: bool, value: u128, exp: i64, sticky: bool) -> General {
    let lz = value.leading_zeros();
    let v = value << lz;
    let (sig, rem) = ((v >> 64) as u64, v as u64);
    let up = rem > TOP || rem == TOP && (sticky || sig & 1 != 0);
    round(neg, exp + 127 - i64::from(lz), sig, up)
}

/// The exponent after `letter`; absent or incomplete exponents are zero.
fn exponent(s: &[u8], letter: u8) -> i64 {
    let Some((first, mut rest)) = s.split_first() else {
        return 0;
    };
    if first.to_ascii_uppercase() != letter {
        return 0;
    }
    let neg = rest.first() == Some(&b'-');
    if neg || rest.first() == Some(&b'+') {
        rest = &rest[1..];
    }
    let mut e = 0i64;
    for c in rest.iter().take_while(|c| c.is_ascii_digit()) {
        if e >= 1_000_000_000_000 {
            break;
        }
        e = e * 10 + i64::from(c - b'0');
    }
    if neg { -e } else { e }
}

/// `s` starts after `0x`. The `0` alone is already a successful conversion.
#[cold]
fn hex(s: &[u8], neg: bool) -> General {
    let (mut dot, mut full, mut guard, mut sticky) = (false, false, false, false);
    let (mut sig, mut power, mut i) = (0u64, 0i64, 0);
    while let Some(&c) = s.get(i) {
        if c == b'.' && !dot {
            dot = true;
            i += 1;
            continue;
        }
        let Some(d) = char::from(c).to_digit(16).map(u64::from) else {
            break;
        };
        if dot {
            power -= 4;
        }
        if full {
            sticky |= d != 0;
            power += 4;
        } else if sig >> 60 == 0 {
            sig = (sig << 4) | d;
        } else {
            let room = sig.leading_zeros();
            let extra = 4 - room;
            sig = (sig << room) | (d >> extra);
            guard = (d >> (extra - 1)) & 1 != 0;
            sticky = d & ((1 << (extra - 1)) - 1) != 0;
            power += i64::from(extra);
            full = true;
        }
        i += 1;
    }
    if sig == 0 {
        return ZERO;
    }
    let pad = sig.leading_zeros();
    sig <<= pad;
    power += exponent(&s[i..], b'P') + 63 - i64::from(pad);
    if power < SUBNORMAL - 1 {
        return ZERO;
    }
    if power < MIN_EXP {
        // glibc overwrites the previous round bit here instead of folding it
        // into the sticky bit, and upstream reproduces that.
        let shift = (MIN_EXP - power) as u32;
        sticky |= sig & ((1 << (shift - 1)) - 1) != 0;
        guard = (sig >> (shift - 1)) & 1 != 0;
        sig = sig.checked_shr(shift).unwrap_or(0);
    }
    round(neg, power, sig, guard && (sticky || sig & 1 != 0))
}

/// Exactly rounds `m / d * 2^e`.
fn ratio(neg: bool, m: &BigUint, d: &BigUint, e: i64, sticky: bool) -> General {
    let mut k = m.bits() as i64 - d.bits() as i64;
    let below = if k >= 0 {
        *m < (d << (k as u64))
    } else {
        (m << (-k as u64)) < *d
    };
    k -= i64::from(below);
    let power = k + e;
    if power > MAX_EXP {
        return infinity(neg);
    }
    if power < SUBNORMAL - 1 {
        return ZERO;
    }
    // Normal numbers keep 64 bits; subnormals share one fixed grid.
    let scale = if power < MIN_EXP {
        e - SUBNORMAL
    } else {
        63 - k
    };
    let (num, den) = if scale >= 0 {
        (m << scale as u64, d.clone())
    } else {
        (m.clone(), d << -scale as u64)
    };
    let quotient = &num / &den;
    let rem = num - &quotient * &den;
    let sig = quotient.iter_u64_digits().next().unwrap_or(0);
    let up = match (rem << 1u32).cmp(&den) {
        Ordering::Greater => true,
        Ordering::Equal => sticky || sig & 1 != 0,
        Ordering::Less => false,
    };
    round(neg, power, sig, up)
}

const POW5_SMALL: [u64; 28] = {
    let mut powers = [1; 28];
    let mut e = 1;
    while e < 28 {
        powers[e] = powers[e - 1] * 5;
        e += 1;
    }
    powers
};

/// `value * 10^e` through a 128-bit power of five (Eisel-Lemire). `None` when
/// the truncated product is too close to a rounding boundary.
#[inline]
pub fn eisel_lemire(neg: bool, value: u64, e: i64) -> Option<General> {
    if value == 0 {
        return None;
    }
    let index = usize::try_from(e + 325).ok()?;
    let (hi, lo) = *POW5.get(index)?;
    let lz = value.leading_zeros();
    let m = u128::from(value << lz);
    let low = (m * u128::from(lo)) >> 64;
    let product = m * u128::from(hi) + low;
    let shift = product.leading_zeros();
    let product = product << shift;
    let (sig, rem) = ((product >> 64) as u64, product as u64);
    let frac = rem & (TOP - 1);
    if !(4..=TOP - 5).contains(&frac) {
        return None;
    }
    // floor(e * log2(5))
    let log = (e * 1_217_359) >> 19;
    let exp = e + 63 - i64::from(lz) + log + i64::from(shift == 0);
    Some(round(neg, exp, sig, rem >= TOP))
}

/// Appends the digits of `s[i..end]` to `value`. Returns the end of the digits.
#[inline(always)]
fn digits(s: &[u8], mut i: usize, end: usize, value: &mut u64) -> usize {
    while i < end {
        let d = s[i].wrapping_sub(b'0');
        if d > 9 {
            break;
        }
        *value = *value * 10 + u64::from(d);
        i += 1;
    }
    i
}

/// Up to 18 significant digits and a moderate exponent; the rest is `slow`.
#[inline(always)]
pub fn decimal(s: &[u8], neg: bool) -> General {
    const MOST: usize = 18;
    let n = s.len();
    let zeros = |mut i: usize| {
        while i < n && s[i] == b'0' {
            i += 1;
        }
        i
    };
    let more = |i: usize| i < n && s[i].is_ascii_digit();
    let first = zeros(0);
    let mut any = first > 0;
    let mut value = 0;
    let mut i = digits(s, first, n.min(first + MOST), &mut value);
    let mut significant = i - first;
    if significant == MOST && more(i) {
        return slow(s, neg);
    }
    let mut frac = 0;
    if i < n && s[i] == b'.' {
        let point = i + 1;
        let start = if significant == 0 {
            zeros(point)
        } else {
            point
        };
        any |= start > point;
        let end = n.min(start + MOST - significant);
        i = start;
        if end - i >= 4
            && let Some(four) = s[i..].first_chunk()
            && let Some(four) = parse8(u64::from(u32::from_le_bytes(*four)), 4)
        {
            value = value * 10_000 + four;
            i += 4;
        }
        i = digits(s, i, end, &mut value);
        significant += i - start;
        frac = i - point;
        if significant == MOST && more(i) {
            return slow(s, neg);
        }
    }
    if significant == 0 {
        return if any { ZERO } else { NONE };
    }
    let e = match s[i..] {
        [] => 0,
        [
            b'e' | b'E',
            sign @ (b'+' | b'-'),
            a @ b'0'..=b'9',
            b @ b'0'..=b'9',
        ] => {
            let e = i64::from(a - b'0') * 10 + i64::from(b - b'0');
            if sign == b'-' { -e } else { e }
        }
        _ => exponent(&s[i..], b'E'),
    } - frac as i64;
    if (0..=27).contains(&e) {
        // 5^27 is below 2^63, so the product is exact.
        let product = u128::from(value) * u128::from(POW5_SMALL[e as usize]);
        let Ok(low) = u64::try_from(product) else {
            return round_u128(neg, product, e, false);
        };
        let pad = low.leading_zeros();
        return round(neg, e + 63 - i64::from(pad), low << pad, false);
    }
    eisel_lemire(neg, value, e).unwrap_or_else(|| slow(s, neg))
}

/// Exact for any length and exponent.
#[cold]
pub fn slow(s: &[u8], neg: bool) -> General {
    let (mut dot, mut any, mut fits, mut sticky) = (false, false, true, false);
    let (mut value, mut frac, mut significant, mut first, mut i) = (0u64, 0i64, 0usize, 0, 0);
    while let Some(&c) = s.get(i) {
        if c.is_ascii_digit() {
            any = true;
            frac += i64::from(dot);
            let d = u64::from(c - b'0');
            if d != 0 || significant > 0 {
                if significant == 0 {
                    first = i;
                }
                significant += 1;
                sticky |= significant > KEEP && d != 0;
                if fits {
                    match value.checked_mul(10).and_then(|v| v.checked_add(d)) {
                        Some(v) => value = v,
                        None => fits = false,
                    }
                }
            }
        } else if c == b'.' && !dot {
            dot = true;
        } else {
            break;
        }
        i += 1;
    }
    if !any {
        return NONE;
    }
    if significant == 0 {
        return ZERO;
    }
    let mut e = exponent(&s[i..], b'E') - frac;
    let order = e + significant as i64 - 1;
    if order > 4932 {
        return infinity(neg);
    }
    if order < -4951 {
        return ZERO;
    }
    // 5^27 is the largest power of five below 2^63, so products fit 128 bits and
    // quotients keep more than 64.
    if fits && (-27..=27).contains(&e) {
        let five = 5u128.pow(e.unsigned_abs() as u32);
        if e >= 0 {
            return round_u128(neg, u128::from(value) * five, e, false);
        }
        let num = u128::from(value);
        let shift = num.leading_zeros();
        let num = num << shift;
        return round_u128(neg, num / five, e - i64::from(shift), num % five != 0);
    }
    let keep = significant.min(KEEP);
    e += (significant - keep) as i64;
    let mantissa = if fits {
        BigUint::from(value)
    } else {
        let digits: Vec<u8> = s[first..i]
            .iter()
            .filter(|c| **c != b'.')
            .take(keep)
            .map(|c| c - b'0')
            .collect();
        BigUint::from_radix_be(&digits, 10).expect("decimal digits")
    };
    let five = BigUint::from(5u8).pow(e.unsigned_abs() as u32);
    if e < 0 {
        ratio(neg, &mantissa, &five, e, sticky)
    } else {
        ratio(neg, &(mantissa * five), &BigUint::from(1u8), e, sticky)
    }
}

#[inline(always)]
pub fn general(s: &[u8]) -> General {
    let blanks = s.iter().take_while(|c| matches!(**c, b' ' | 9..=13));
    let mut s = &s[blanks.count()..];
    let neg = s.first() == Some(&b'-');
    if neg || s.first() == Some(&b'+') {
        s = &s[1..];
    }
    let word = |w: &[u8]| s.get(..3).is_some_and(|h| h.eq_ignore_ascii_case(w));
    match s {
        [b'0', b'x' | b'X', rest @ ..] => hex(rest, neg),
        [b'0'..=b'9' | b'.', ..] => decimal(s, neg),
        _ if word(b"inf") => infinity(neg),
        _ if word(b"nan") => {
            if neg {
                NEG_NAN
            } else {
                NAN
            }
        }
        _ => NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> General {
        general(s.as_bytes())
    }

    #[test]
    fn values_are_strictly_ordered() {
        let order = [
            "x",
            "-nan",
            "nan",
            "-inf",
            "-1e4000",
            "-1",
            "-1e-4000",
            "0",
            "1e-4950",
            "0x1p-3",
            ".5",
            "1",
            "1.0000000000000000001084202172485504435",
            "0x10",
            "1e30",
            "1e4932",
            "inf",
        ];
        for w in order.windows(2) {
            assert!(g(w[0]) < g(w[1]), "{} < {}", w[0], w[1]);
        }
    }

    #[test]
    fn spellings_of_one_value_are_equal() {
        for (a, b) in [
            ("-0", "0x"),
            ("1e", "1"),
            ("1e+", "1"),
            ("100", "1e2"),
            ("0x.8", "0.5"),
            ("9007199254740993", "9007199254740993.0"),
            ("1e5000", "inf"),
            ("1e-5000", "0"),
            ("  +2", "2"),
        ] {
            assert_eq!(g(a), g(b), "{a} = {b}");
        }
    }

    #[test]
    #[inline]
    fn eisel_lemire_matches_exact_arithmetic() {
        let mut value = 1u64;
        for e in -325i64..=325 {
            value = (value.wrapping_mul(0x9E37_79B9_7F4A_7C15) % 1_000_000_000_000_000_000) | 1;
            for v in [value, value % 1000, 1] {
                if let Some(got) = eisel_lemire(false, v, e) {
                    let text = format!("{v}e{e}");
                    assert_eq!(got, slow(text.as_bytes(), false), "{text}");
                }
            }
        }
    }

    #[test]
    fn exact_fast_path_matches_big_integers() {
        for value in [
            1u64,
            3,
            7,
            12345,
            u64::MAX,
            u64::MAX - 1,
            1 << 63,
            999_999_999_999_999_999,
        ] {
            for e in -27i64..=27 {
                let five = BigUint::from(5u8).pow(e.unsigned_abs() as u32);
                let m = BigUint::from(value);
                let want = if e < 0 {
                    ratio(false, &m, &five, e, false)
                } else {
                    ratio(false, &(m * five), &BigUint::from(1u8), e, false)
                };
                assert_eq!(g(&format!("{value}e{e}")), want, "{value}e{e}");
                assert_eq!(slow(format!("{value}e{e}").as_bytes(), false), want);
            }
        }
    }
}
