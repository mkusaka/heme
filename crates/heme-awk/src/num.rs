//! Numeric parsing and number formatting with AWK semantics.

use std::fmt::Write;

#[cfg(test)]
#[path = "tests/num.rs"]
mod ported;

/// Result of reading a number from the start of a string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parsed {
    pub val: f64,
    /// The whole string, apart from surrounding blanks, is a number.
    pub strnum: bool,
}

const NOT_A_NUMBER: Parsed = Parsed {
    val: 0.0,
    strnum: false,
};

pub const POW10: [f64; 23] = [
    1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

fn is_space(b: u8) -> bool {
    b == b' ' || (9..=13).contains(&b)
}

/// Reads plain decimal text of up to 15 digits, by far the most common form in input. All
/// other text gives `None`, including text that is a number in some other form.
#[inline(always)]
pub fn parse_short(s: &[u8]) -> Option<f64> {
    if s.is_empty() || s.len() > 16 {
        return None;
    }
    let (mut acc, mut digits, mut point) = (0u64, 0, None);
    for &c in s {
        let d = c.wrapping_sub(b'0');
        if d <= 9 {
            acc = acc * 10 + u64::from(d);
            digits += 1;
        } else if c == b'.' && point.is_none() {
            point = Some(digits);
        } else {
            return None;
        }
    }
    if digits == 0 || digits > 15 {
        return None;
    }
    // Both numbers are exact, so one division rounds correctly.
    Some(match point {
        Some(p) if p < digits => acc as f64 / POW10[digits - p],
        _ => acc as f64,
    })
}

pub fn parse(s: &[u8]) -> Parsed {
    let Some(&b0) = s.first() else {
        return NOT_A_NUMBER;
    };
    if b0 > b'9' {
        return NOT_A_NUMBER;
    }
    // Up to 15 digits fit exactly in an f64, so one division rounds correctly.
    if s.len() <= 16 {
        let neg = b0 == b'-';
        let (mut acc, mut digits, mut frac, mut dot, mut ok) = (0u64, 0, 0usize, false, true);
        for &c in &s[usize::from(neg)..] {
            let d = c.wrapping_sub(b'0');
            if d <= 9 {
                acc = acc * 10 + u64::from(d);
                digits += 1;
                frac += usize::from(dot);
            } else if c == b'.' && !dot {
                dot = true;
            } else {
                ok = false;
                break;
            }
        }
        if ok && (1..=15).contains(&digits) {
            let mut v = acc as f64;
            if frac > 0 {
                v /= POW10[frac];
            }
            return Parsed {
                val: if neg { -v } else { v },
                strnum: true,
            };
        }
    }
    parse_slow(s)
}

fn parse_slow(s: &[u8]) -> Parsed {
    let n = s.len();
    let mut i = s.iter().take_while(|b| is_space(**b)).count();
    let rest_blank = |from: usize| s[from..].iter().all(|b| is_space(*b));
    let neg = s.get(i) == Some(&b'-');
    let signed = neg || s.get(i) == Some(&b'+');
    i += usize::from(signed);
    if i >= n {
        return NOT_A_NUMBER;
    }
    // C99 hexadecimal text is the number 0 followed by junk.
    if s[i] == b'0' && i + 2 < n && s[i + 1] | 32 == b'x' && s[i + 2].is_ascii_hexdigit() {
        return NOT_A_NUMBER;
    }
    if !s[i].is_ascii_digit() && s[i] != b'.' {
        if signed && n - i >= 3 && (n - i == 3 || is_space(s[i + 3])) {
            let word = &s[i..i + 3];
            let v = if word.eq_ignore_ascii_case(b"inf") {
                f64::INFINITY
            } else if word.eq_ignore_ascii_case(b"nan") {
                f64::NAN.copysign(1.0)
            } else {
                return NOT_A_NUMBER;
            };
            return Parsed {
                val: if neg { -v } else { v },
                strnum: rest_blank(i + 3),
            };
        }
        return NOT_A_NUMBER;
    }
    let start = i;
    let mut dot = false;
    let mut digits = 0;
    while i < n && (s[i].is_ascii_digit() || (s[i] == b'.' && !dot)) {
        if s[i] == b'.' {
            dot = true;
        } else {
            digits += 1;
        }
        i += 1;
    }
    if digits == 0 {
        return NOT_A_NUMBER;
    }
    let nonzero = s[start..i].iter().any(|b| (b'1'..=b'9').contains(b));
    if i < n && s[i] | 32 == b'e' {
        let mut j = i + 1;
        if j < n && (s[j] == b'+' || s[j] == b'-') {
            j += 1;
        }
        let exp = s[j..].iter().take_while(|b| b.is_ascii_digit()).count();
        if exp > 0 {
            i = j + exp;
        }
    }
    let text = std::str::from_utf8(&s[start..i]).expect("ASCII number");
    let mut v: f64 = text.parse().expect("validated number");
    // Overflow and underflow are usable as numbers but do not compare as numbers.
    let ranged = v.is_finite() && (v != 0.0 || !nonzero);
    if neg {
        v = -v;
    }
    Parsed {
        val: v,
        strnum: ranged && rest_blank(i),
    }
}

pub fn to_num(s: &[u8]) -> f64 {
    parse_short(s).unwrap_or_else(|| parse(s).val)
}

/// Truncating conversion that saturates; NaN becomes 0.
pub fn to_i64(x: f64) -> i64 {
    x as i64
}

/// `%u`-style conversion: negatives wrap, other out-of-range values saturate.
pub fn to_u64_wrap(x: f64) -> u64 {
    let t = x.trunc();
    if !t.is_finite() {
        0
    } else if t >= 0.0 {
        t as u64
    } else if t >= -9_223_372_036_854_775_808.0 {
        (t as i64) as u64
    } else {
        0
    }
}

/// `%c`-style conversion.
pub fn to_i64_wrap(x: f64) -> i64 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    if t >= 9_223_372_036_854_775_808.0 {
        if t < 18_446_744_073_709_551_616.0 {
            (t as u64) as i64
        } else {
            i64::MAX
        }
    } else {
        t as i64
    }
}

const PAIRS: &[u8; 200] = b"0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

/// Formats an integer into the tail of `buf` and returns the used part.
pub fn fmt_u64(mut v: u64, buf: &mut [u8; 24]) -> &[u8] {
    let mut at = buf.len();
    while v >= 100 {
        let r = (v % 100) as usize * 2;
        v /= 100;
        at -= 2;
        buf[at..at + 2].copy_from_slice(&PAIRS[r..r + 2]);
    }
    if v >= 10 {
        let r = v as usize * 2;
        at -= 2;
        buf[at..at + 2].copy_from_slice(&PAIRS[r..r + 2]);
    } else {
        at -= 1;
        buf[at] = b'0' + v as u8;
    }
    &buf[at..]
}

pub fn fmt_i64(v: i64, buf: &mut [u8; 24]) -> &[u8] {
    let n = fmt_u64(v.unsigned_abs(), buf).len();
    let mut at = buf.len() - n;
    if v < 0 {
        at -= 1;
        buf[at] = b'-';
    }
    &buf[at..]
}

/// Returns `x` as an integer when it is one in the range that prints without `CONVFMT`.
pub fn as_int(x: f64) -> Option<i64> {
    let i = x as i64;
    (i as f64 == x && i != i64::MAX).then_some(i)
}

pub fn push_int(out: &mut Vec<u8>, v: i64) {
    out.extend_from_slice(fmt_i64(v, &mut [0; 24]));
}

/// Appends a number the way AWK turns numbers into strings: integers are exact and
/// everything else goes through `CONVFMT` or `OFMT`.
pub fn push_num(out: &mut Vec<u8>, x: f64, fmt: &[u8], utf8: bool) {
    if let Some(i) = as_int(x) {
        push_int(out, i);
    } else if x.is_nan() {
        out.extend_from_slice(if x.is_sign_negative() {
            b"-nan"
        } else {
            b"+nan"
        });
    } else if x.is_infinite() {
        out.extend_from_slice(if x < 0.0 { b"-inf" } else { b"+inf" });
    } else if x.trunc() == x {
        if (0.0..18_446_744_073_709_551_616.0).contains(&x) {
            out.extend_from_slice(fmt_u64(x as u64, &mut [0; 24]));
        } else {
            if x < 0.0 {
                out.push(b'-');
            }
            push_float(out, x.abs(), b'g', false, 30, false);
        }
    } else if fmt == b"%.6g" {
        if x < 0.0 {
            out.push(b'-');
        }
        push_float(out, x.abs(), b'g', false, 6, false);
    } else {
        crate::format::push_convfmt(out, x, fmt, utf8);
    }
}

/// Rounds `x * 10^k` to an integer when the result is provably the correctly rounded one.
fn round_scaled(x: f64, k: usize) -> Option<u64> {
    let scaled = x * *POW10.get(k)?;
    if !(1.0..4_503_599_627_370_496.0).contains(&scaled) {
        return None;
    }
    let fl = scaled.floor();
    let frac = scaled - fl;
    let ulp = f64::from_bits(scaled.to_bits() + 1) - scaled;
    ((frac - 0.5).abs() > ulp).then(|| fl as u64 + u64::from(frac > 0.5))
}

fn push_exp(out: &mut Vec<u8>, upper: bool, exp: i32) {
    out.push(if upper { b'E' } else { b'e' });
    out.push(if exp < 0 { b'-' } else { b'+' });
    let e = u64::from(exp.unsigned_abs());
    if e < 10 {
        out.push(b'0');
    }
    out.extend_from_slice(fmt_u64(e, &mut [0; 24]));
}

/// The significant digits of a number; short ones stay off the heap.
struct Digits {
    small: [u8; 24],
    big: Vec<u8>,
    len: usize,
}

impl Digits {
    fn zeros(n: usize) -> Digits {
        let small = [b'0'; 24];
        let big = if n > small.len() {
            vec![b'0'; n]
        } else {
            vec![]
        };
        Digits { small, big, len: n }
    }

    fn get(&self) -> &[u8] {
        let all = if self.big.is_empty() {
            &self.small
        } else {
            &self.big[..]
        };
        &all[..self.len]
    }

    fn push(&mut self, b: u8) {
        match self.small.get_mut(self.len) {
            Some(slot) if self.big.is_empty() => *slot = b,
            _ => {
                if self.big.is_empty() {
                    self.big = self.small.to_vec();
                }
                self.big.push(b);
            }
        }
        self.len += 1;
    }
}

/// Collects what `format!` would print of a number in scientific form.
struct Scientific {
    digits: Digits,
    in_exp: bool,
    neg: bool,
    exp: i32,
}

impl std::fmt::Write for Scientific {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for b in s.bytes() {
            match b {
                b'e' => self.in_exp = true,
                b'-' => self.neg = true,
                b'.' => {}
                _ if self.in_exp => self.exp = self.exp * 10 + i32::from(b - b'0'),
                _ => self.digits.push(b),
            }
        }
        Ok(())
    }
}

/// Significant digits and decimal exponent of finite positive `x`, correctly rounded.
fn digits(x: f64, sig: usize) -> (Digits, i32) {
    // Common case: `%.6g`-sized output of a mid-range value.
    if sig <= 15 && (1e-5..1e15).contains(&x) {
        let mut e = if x >= 1.0 {
            POW10[1..].iter().take_while(|p| x >= **p).count() as i32
        } else {
            -(POW10[1..].iter().take_while(|p| x * **p < 1.0).count() as i32) - 1
        };
        let k = sig as i32 - 1 - e;
        // Below one, `x * 10^n` may round across a power of ten; the digit count check
        // sends such values to the exact path.
        if let Some(n) = usize::try_from(k).ok().and_then(|k| round_scaled(x, k)) {
            let mut buf = [0; 24];
            let mut d = fmt_u64(n, &mut buf);
            if d.len() == sig + 1 && x >= 1.0 && d[1..].iter().all(|b| *b == b'0') && d[0] == b'1' {
                d = &d[..sig];
                e += 1;
            }
            if d.len() == sig {
                let mut out = Digits::zeros(sig);
                out.small[..sig].copy_from_slice(d);
                return (out, e);
            }
        }
    }
    let mut s = Scientific {
        digits: Digits::zeros(0),
        in_exp: false,
        neg: false,
        exp: 0,
    };
    write!(s, "{:.*e}", sig - 1, x).expect("formatting into memory");
    (s.digits, if s.neg { -s.exp } else { s.exp })
}

/// Appends `%f`, `%e` or `%g` output for a finite, non-negative number.
pub fn push_float(out: &mut Vec<u8>, x: f64, mode: u8, upper: bool, prec: usize, alt: bool) {
    let zeros = |out: &mut Vec<u8>, n: usize| out.resize(out.len() + n, b'0');
    match mode {
        b'f' => {
            if let Some(n) = round_scaled(x, prec) {
                let mut buf = [0; 24];
                let d = fmt_u64(n, &mut buf);
                if d.len() > prec {
                    let (int, frac) = d.split_at(d.len() - prec);
                    out.extend_from_slice(int);
                    if prec > 0 || alt {
                        out.push(b'.');
                    }
                    out.extend_from_slice(frac);
                } else {
                    out.extend_from_slice(b"0.");
                    zeros(out, prec - d.len());
                    out.extend_from_slice(d);
                }
                return;
            }
            std::io::Write::write_fmt(out, format_args!("{x:.prec$}"))
                .expect("formatting into memory");
            if prec == 0 && alt {
                out.push(b'.');
            }
        }
        b'e' => {
            let (d, exp) = if x == 0.0 {
                (Digits::zeros(prec + 1), 0)
            } else {
                digits(x, prec + 1)
            };
            let d = d.get();
            out.push(d[0]);
            if prec > 0 || alt {
                out.push(b'.');
            }
            out.extend_from_slice(&d[1..]);
            push_exp(out, upper, exp);
        }
        _ => {
            let prec = prec.max(1);
            if x == 0.0 {
                out.push(b'0');
                if alt {
                    out.push(b'.');
                    zeros(out, prec - 1);
                }
                return;
            }
            let (d, exp) = digits(x, prec);
            let mut d = d.get();
            if !alt {
                while let [rest @ .., b'0'] = d
                    && !rest.is_empty()
                {
                    d = rest;
                }
            }
            if exp < -4 || exp >= prec as i32 {
                out.push(d[0]);
                if d.len() > 1 || alt {
                    out.push(b'.');
                }
                out.extend_from_slice(&d[1..]);
                push_exp(out, upper, exp);
            } else if exp >= 0 {
                let (int, frac) = d.split_at(d.len().min(exp as usize + 1));
                out.extend_from_slice(int);
                zeros(out, exp as usize + 1 - int.len());
                if !frac.is_empty() || alt {
                    out.push(b'.');
                }
                out.extend_from_slice(frac);
            } else {
                out.extend_from_slice(b"0.");
                zeros(out, (-exp - 1) as usize);
                out.extend_from_slice(d);
            }
        }
    }
}

/// Appends `%a` output without the leading `0x`.
pub fn push_hex_float(out: &mut Vec<u8>, x: f64, upper: bool, prec: Option<usize>, alt: bool) {
    let p = if upper { b'P' } else { b'p' };
    let bits = x.to_bits() & !(1 << 63);
    let raw_exp = (bits >> 52) as i32;
    let mut lead = u64::from(raw_exp != 0);
    let mut exp = if x == 0.0 { 0 } else { raw_exp.max(1) - 1023 };
    let mut mant = bits & ((1 << 52) - 1);
    if let Some(prec) = prec
        && prec < 13
    {
        let drop = (13 - prec) * 4;
        let full = (lead << 52) | mant;
        let (half, rem) = (1u64 << (drop - 1), full & ((1 << drop) - 1));
        let mut top = full >> drop;
        if rem > half || (rem == half && top & 1 == 1) {
            top += 1;
        }
        let full = top << drop;
        lead = full >> 52;
        mant = full & ((1 << 52) - 1);
        if lead == 2 {
            lead = 1;
            exp += 1;
        }
    }
    out.push(b'0' + lead as u8);
    let mut hex = format!("{mant:013x}").into_bytes();
    match prec {
        Some(prec) => hex.resize(prec, b'0'),
        None => {
            while hex.last() == Some(&b'0') {
                hex.pop();
            }
        }
    }
    if upper {
        hex.make_ascii_uppercase();
    }
    if !hex.is_empty() || alt {
        out.push(b'.');
    }
    out.extend_from_slice(&hex);
    out.push(p);
    out.push(if exp < 0 { b'-' } else { b'+' });
    out.extend_from_slice(fmt_u64(u64::from(exp.unsigned_abs()), &mut [0; 24]));
}

/// Remainder with the sign of the dividend; `b` is not zero.
pub fn rem(a: f64, b: f64) -> f64 {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if a.abs() <= EXACT && b.abs() <= EXACT {
        let (x, y) = (a as i64, b as i64);
        if x as f64 == a && y as f64 == b {
            // An integer division is much faster than `fmod`. A zero keeps the sign.
            return ((x % y) as f64).copysign(a);
        }
    }
    // Rust's `%` is C `fmod`.
    a % b
}

/// Exponentiation that multiplies for small integer exponents, so `25^2` is exact.
pub fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return 1.0;
    }
    if y == 2.0 {
        return x * x;
    }
    if y == 1.0 {
        return x;
    }
    if y.trunc() == y && y.abs() <= 64.0 {
        let (mut e, mut acc, mut base) = (y.abs() as u32, 1.0, x);
        while e > 0 {
            if e & 1 != 0 {
                acc *= base;
            }
            e >>= 1;
            if e > 0 {
                base *= base;
            }
        }
        if y > 0.0 {
            return acc;
        }
        if f64::is_finite(acc) {
            return 1.0 / acc;
        }
    }
    heme_math::pow(x, y)
}

/// The BSD `random()` generator behind `rand()`.
pub struct Rand {
    pub seed: i64,
    r: [u32; 34],
    index: usize,
}

impl Rand {
    pub fn new(seed: i64) -> Rand {
        let mut r = [0u32; 34];
        let mut x = i64::from(if seed <= 0 { 0 } else { seed as u32 } as i32);
        r[0] = x as u32;
        for slot in &mut r[1..31] {
            if x == 0 {
                x = 123_459_876;
            }
            x = 16_807 * (x % 127_773) - 2_836 * (x / 127_773);
            if x < 0 {
                x += 2_147_483_647;
            }
            *slot = x as u32;
        }
        r.copy_within(0..3, 31);
        let mut g = Rand { seed, r, index: 34 };
        for _ in 34..344 {
            g.step();
        }
        g
    }

    fn step(&mut self) -> u32 {
        let i = self.index % 34;
        self.r[i] = self.r[(i + 31) % 34].wrapping_add(self.r[(i + 3) % 34]);
        self.index += 1;
        self.r[i]
    }

    pub fn next(&mut self) -> f64 {
        f64::from(self.step() >> 1) / 2_147_483_648.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(x: f64, mode: u8, prec: usize) -> String {
        let mut v = Vec::new();
        push_float(&mut v, x, mode, false, prec, false);
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn short_decimals_agree_with_the_full_parser() {
        let mut s = 5u64;
        for _ in 0..40_000 {
            let mut text = vec![];
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            for _ in 0..(s >> 40) % 19 {
                s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text.push(b"0123456789012345678901.-"[(s >> 40) as usize % 24]);
            }
            if let Some(x) = parse_short(&text) {
                let full = parse(&text);
                assert!(full.strnum && full.val.to_bits() == x.to_bits(), "{text:?}");
            }
        }
    }

    #[test]
    fn classifies_numeric_strings() {
        for s in ["1", " 1 ", "-1.5e3", ".5", "5.", "+inf", "-nan ", "0e999"] {
            assert!(parse(s.as_bytes()).strnum, "{s}");
        }
        for s in [
            "", " ", "-", ".", "1x", "0x10", "inf", "1e999", "1e-999", "e5",
        ] {
            assert!(!parse(s.as_bytes()).strnum, "{s}");
        }
        assert_eq!(to_num(b"3abc"), 3.0);
        assert_eq!(to_num(b"1e"), 1.0);
        assert_eq!(to_num(b"-0x1f"), 0.0);
        assert_eq!(to_num(b"123456789012345678901"), 123456789012345678901.0);
    }

    #[test]
    fn fast_float_output_matches_exact_output() {
        // The fast paths must agree with the exact formatter, including near ties.
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..200_000u32 {
            s = s.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
            let scale = POW10[(s >> 60) as usize];
            let x = f64::from((s >> 20) as u32) / scale + f64::from(i % 8) / 8.0;
            if x == 0.0 {
                continue;
            }
            for prec in [0, 1, 2, 6] {
                assert_eq!(show(x, b'f', prec), format!("{x:.prec$}"), "{x:e}");
                let (d, e) = digits(x, prec + 1);
                let exact = format!("{x:.prec$e}");
                let (m, ex) = exact.split_once('e').unwrap();
                assert_eq!(
                    String::from_utf8_lossy(d.get()),
                    m.replace('.', ""),
                    "{x:e}"
                );
                assert_eq!(e.to_string(), ex, "{x:e}");
            }
        }
    }

    #[test]
    fn integer_remainder_matches_fmod() {
        let vals = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            3.0,
            7.0,
            -7.0,
            2.5,
            1e15,
            9_007_199_254_740_992.0,
            1e300,
        ];
        for a in vals {
            for b in vals.into_iter().filter(|b| *b != 0.0) {
                assert_eq!(rem(a, b).to_bits(), (a % b).to_bits(), "{a} % {b}");
            }
        }
    }

    #[test]
    fn matches_bsd_random() {
        let mut r = Rand::new(1);
        assert_eq!((r.next() * 1e6) as u32, 840_187);
        assert_eq!((r.next() * 1e6) as u32, 394_382);
    }
}
