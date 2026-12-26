//! Number text: decNumber-style layout for literals and jq's double format for computed numbers.
use std::cmp::Ordering;

const MAX_EXP: i64 = 999_999_999;
const ETINY: i64 = -1_147_483_646;
const EXP_CAP: i64 = 100_000_000_000_000;
const DBL_MAX: &str = "1.7976931348623157e+308";

/// A number literal kept as written, with its double.
pub struct Lit {
    pub text: Box<str>,
    pub f: f64,
}

fn needs_relayout(d: &[u8]) -> bool {
    if d.len() < 3 {
        return false;
    }
    let p = usize::from(d[0] == b'-');
    let tiny = d.len() - p >= 9 && &d[p..p + 8] == b"0.000000";
    tiny || memchr::memchr2(b'e', b'E', d).is_some()
}

struct Sci<'a> {
    /// All mantissa digits with the leading zeros removed (one digit at least).
    digits: std::borrow::Cow<'a, [u8]>,
    decpt: i64,
    neg_exp: bool,
    overflow: bool,
}

fn parse_sci(data: &[u8], trim: bool) -> Sci<'static> {
    let mut raw = Vec::with_capacity(data.len());
    let (mut i, mut int_len, mut dot) = (0, 0i64, false);
    while i < data.len() {
        match data[i] {
            c @ b'0'..=b'9' => {
                raw.push(c);
                int_len += i64::from(!dot);
            }
            b'.' => dot = true,
            _ => break,
        }
        i += 1;
    }
    let (mut neg_exp, mut overflow, mut exp) = (false, false, 0i64);
    if i < data.len() {
        i += 1;
        if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
            neg_exp = data[i] == b'-';
            i += 1;
        }
        while i < data.len() && data[i].is_ascii_digit() {
            if exp >= EXP_CAP {
                overflow = true;
            } else {
                exp = exp * 10 + i64::from(data[i] - b'0');
            }
            i += 1;
        }
        if neg_exp {
            exp = -exp;
        }
    }
    let mut hi = raw.len();
    while trim && hi > 1 && raw[hi - 1] == b'0' {
        hi -= 1;
    }
    let mut lo = 0;
    while lo + 1 < hi && raw[lo] == b'0' {
        lo += 1;
    }
    raw.truncate(hi);
    raw.drain(..lo);
    Sci {
        digits: raw.into(),
        decpt: int_len - lo as i64 + exp,
        neg_exp,
        overflow,
    }
}

fn push_exp(out: &mut Vec<u8>, e: i64, pad: bool) {
    out.push(if e < 0 { b'-' } else { b'+' });
    let v = e.unsigned_abs();
    if pad && v < 10 {
        out.push(b'0');
    }
    out.extend_from_slice(itoa(v, &mut [0; 20]));
}

fn push_sci(out: &mut Vec<u8>, neg: bool, d: &[u8], ch: u8, e: i64, pad: bool) {
    if neg {
        out.push(b'-');
    }
    out.push(d[0]);
    if d.len() > 1 {
        out.push(b'.');
        out.extend_from_slice(&d[1..]);
    }
    out.push(ch);
    push_exp(out, e, pad);
}

fn push_plain(out: &mut Vec<u8>, neg: bool, d: &[u8], decpt: i64) {
    if neg {
        out.push(b'-');
    }
    let zeros = |out: &mut Vec<u8>, n: i64| out.resize(out.len() + n as usize, b'0');
    if decpt <= 0 {
        out.extend_from_slice(b"0.");
        zeros(out, -decpt);
        out.extend_from_slice(d);
    } else if decpt >= d.len() as i64 {
        out.extend_from_slice(d);
        zeros(out, decpt - d.len() as i64);
    } else {
        out.extend_from_slice(&d[..decpt as usize]);
        out.push(b'.');
        out.extend_from_slice(&d[decpt as usize..]);
    }
}

/// Keeps `keep` digits, rounding half up. Returns the digits and the decimal point position.
fn round_half_up(d: &[u8], keep: usize, decpt: i64) -> (Vec<u8>, i64) {
    let mut out = d[..keep].to_vec();
    if d[keep] < b'5' {
        return (out, decpt);
    }
    let mut p = keep;
    while p > 0 && out[p - 1] == b'9' {
        out[p - 1] = b'0';
        p -= 1;
    }
    if p == 0 {
        out.insert(0, b'1');
        return (out, decpt + 1);
    }
    out[p - 1] += 1;
    (out, decpt)
}

pub fn push_literal(out: &mut Vec<u8>, text: &str) {
    let d = text.as_bytes();
    if !needs_relayout(d) {
        out.extend_from_slice(d);
        return;
    }
    let neg = d[0] == b'-';
    let s = parse_sci(&d[usize::from(neg)..], false);
    let zero = s.digits.len() == 1 && s.digits[0] == b'0';
    if !s.neg_exp && (s.overflow || s.decpt - 1 > MAX_EXP) {
        if zero {
            push_sci(out, neg, &s.digits, b'E', MAX_EXP, false);
        } else {
            if neg {
                out.push(b'-');
            }
            out.extend_from_slice(DBL_MAX.as_bytes());
        }
        return;
    }
    if s.neg_exp && s.overflow {
        push_sci(out, neg, b"0", b'E', ETINY, false);
        return;
    }
    let n = s.digits.len() as i64;
    let low = s.decpt - n;
    if low < ETINY {
        let drop = ETINY - low;
        if zero || drop > n {
            push_sci(out, neg, b"0", b'E', ETINY, false);
        } else if drop == n {
            let one: &[u8] = if s.digits[0] >= b'5' { b"1" } else { b"0" };
            push_sci(out, neg, one, b'E', ETINY, false);
        } else {
            let (r, p) = round_half_up(&s.digits, (n - drop) as usize, s.decpt);
            push_sci(out, neg, &r, b'E', p - 1, false);
        }
    } else if low > 0 || s.decpt - 1 < -6 {
        push_sci(out, neg, &s.digits, b'E', s.decpt - 1, false);
    } else {
        push_plain(out, neg, &s.digits, s.decpt);
    }
}

const PAIRS: &[u8; 200] = b"0001020304050607080910111213141516171819\
2021222324252627282930313233343536373839\
4041424344454647484950515253545556575859\
6061626364656667686970717273747576777879\
8081828384858687888990919293949596979899";

pub fn itoa(mut v: u64, buf: &mut [u8; 20]) -> &[u8] {
    let mut i = 20;
    while v >= 100 {
        let r = (v % 100) as usize * 2;
        v /= 100;
        i -= 2;
        buf[i..i + 2].copy_from_slice(&PAIRS[r..r + 2]);
    }
    if v >= 10 {
        i -= 2;
        buf[i..i + 2].copy_from_slice(&PAIRS[v as usize * 2..v as usize * 2 + 2]);
    } else {
        i -= 1;
        buf[i] = b'0' + v as u8;
    }
    &buf[i..]
}

pub fn push_i64(out: &mut Vec<u8>, v: i64) {
    if v < 0 {
        out.push(b'-');
    }
    out.extend_from_slice(itoa(v.unsigned_abs(), &mut [0; 20]));
}

/// jq breaks a tie between two equally close shortest forms toward the even digit; Rust rounds up.
fn even_tie(x: f64, d: &[u8]) -> Option<Vec<u8>> {
    let last = d.last()?;
    // The exact value has one digit more than the short form, so short forms cannot tie.
    if d.len() < 15 || last % 2 == 0 {
        return None;
    }
    let mut even = d.to_vec();
    *even.last_mut()? -= 1;
    let exact = format!("{x:.40e}");
    let exact = exact.split('e').next()?.bytes().filter(u8::is_ascii_digit);
    let tie = even
        .iter()
        .copied()
        .chain(*b"5")
        .chain(std::iter::repeat(b'0'));
    exact.eq(tie.take(41)).then_some(even)
}

pub fn push_double(out: &mut Vec<u8>, x: f64) {
    if x.is_nan() {
        out.extend_from_slice(b"null");
        return;
    }
    let neg = x.is_sign_negative();
    if x.is_infinite() || x == 0.0 {
        if neg {
            out.push(b'-');
        }
        out.extend_from_slice(if x == 0.0 { b"0" } else { DBL_MAX.as_bytes() });
        return;
    }
    if x.abs() <= 999_999_999_999_999.0 && x.trunc() == x {
        push_i64(out, x as i64);
        return;
    }
    // Shortest round-trip digits.
    use std::io::Write;
    let mut tmp = [0u8; 32];
    let mut cur = &mut tmp[..];
    let _ = write!(cur, "{:e}", x.abs());
    let used = 32 - cur.len();
    let mut s = parse_sci(&tmp[..used], true);
    if let Some(even) = even_tie(x.abs(), &s.digits) {
        s.digits = even.into();
    }
    let n = s.digits.len() as i64;
    if s.decpt <= -4 || s.decpt > n + 15 {
        push_sci(out, neg, &s.digits, b'e', s.decpt - 1, true);
    } else {
        push_plain(out, neg, &s.digits, s.decpt);
    }
}

/// The value of a canonical integer literal of at most 18 digits (no `-0`, no leading zeros).
pub fn canon_int(d: &[u8]) -> Option<i64> {
    let neg = d.first() == Some(&b'-');
    let b = &d[usize::from(neg)..];
    if b.is_empty() || b.len() > 18 || (b[0] == b'0' && (b.len() > 1 || neg)) {
        return None;
    }
    let mut v = 0i64;
    for c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + i64::from(c - b'0');
    }
    Some(if neg { -v } else { v })
}

enum Norm {
    NegInf,
    Neg(i64, Vec<u8>),
    Zero,
    Pos(i64, Vec<u8>),
    PosInf,
}

fn norm(t: &str) -> Norm {
    let neg = t.starts_with('-');
    let s = parse_sci(&t.as_bytes()[usize::from(neg)..], true);
    if s.digits.len() == 1 && s.digits[0] == b'0' {
        return Norm::Zero;
    }
    if !s.neg_exp && (s.overflow || s.decpt - 1 > MAX_EXP) {
        return if neg { Norm::NegInf } else { Norm::PosInf };
    }
    if s.neg_exp && s.overflow {
        return Norm::Zero;
    }
    let n = s.digits.len() as i64;
    let low = s.decpt - n;
    let (mut digits, mut decpt) = (s.digits.into_owned(), s.decpt);
    if low < ETINY {
        let drop = ETINY - low;
        if drop > n || (drop == n && digits[0] < b'5') {
            return Norm::Zero;
        }
        if drop == n {
            (digits, decpt) = (b"1".to_vec(), ETINY + 1);
        } else {
            (digits, decpt) = round_half_up(&digits, (n - drop) as usize, decpt);
            while digits.len() > 1 && digits.last() == Some(&b'0') {
                digits.pop();
            }
        }
    }
    if neg {
        Norm::Neg(decpt, digits)
    } else {
        Norm::Pos(decpt, digits)
    }
}

/// Exact decimal comparison of two literals.
pub fn cmp_literal(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    let (x, y) = (norm(a), norm(b));
    let rank = |n: &Norm| match n {
        Norm::NegInf => 0,
        Norm::Neg(..) => 1,
        Norm::Zero => 2,
        Norm::Pos(..) => 3,
        Norm::PosInf => 4,
    };
    match (&x, &y) {
        (Norm::Pos(p, d), Norm::Pos(q, e)) => p.cmp(q).then_with(|| d.cmp(e)),
        (Norm::Neg(p, d), Norm::Neg(q, e)) => p.cmp(q).then_with(|| d.cmp(e)).reverse(),
        _ => rank(&x).cmp(&rank(&y)),
    }
}

pub fn literal_is_zero(t: &str) -> bool {
    matches!(norm(t), Norm::Zero)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(t: &str) -> String {
        let mut v = vec![];
        push_literal(&mut v, t);
        String::from_utf8(v).unwrap()
    }
    fn dbl(x: f64) -> String {
        let mut v = vec![];
        push_double(&mut v, x);
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn literals_keep_their_digits() {
        for (a, b) in [
            ("1.10", "1.10"),
            ("1.10e2", "110"),
            ("1e1000", "1E+1000"),
            ("0.0000001", "1E-7"),
            ("0.0000000", "0E-7"),
            ("-1.5e3", "-1.5E+3"),
            ("1e9999999999", DBL_MAX),
            ("5e-1147483647", "1E-1147483646"),
            ("4e-1147483647", "0E-1147483646"),
        ] {
            assert_eq!(lit(a), b, "{a}");
        }
    }

    #[test]
    fn doubles_use_the_shortest_form() {
        for (a, b) in [
            (1e15, "1000000000000000"),
            (1e17, "1e+17"),
            (1e18, "1e+18"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.5e300, "1.5e+300"),
            (-0.0, "-0"),
            (123456789012345680.0, "123456789012345680"),
        ] {
            assert_eq!(dbl(a), b, "{a}");
        }
    }

    #[test]
    fn ties_go_to_the_even_digit() {
        for (x, want) in [
            (18_369_124_384_849.0 / 32.0, "574035137026.5312"),
            (-6_544_384_936_325_241.0 / 4.0, "-1636096234081310.2"),
            (2_267_733_252_897_779.0 / 4.0, "566933313224444.8"),
        ] {
            let mut out = vec![];
            push_double(&mut out, x);
            assert_eq!(String::from_utf8(out).unwrap(), want);
        }
    }

    #[test]
    fn literal_order_is_exact() {
        assert_eq!(cmp_literal("1.0", "1e0"), Ordering::Equal);
        assert_eq!(
            cmp_literal("100000000000000000001", "100000000000000000000"),
            Ordering::Greater
        );
        assert_eq!(cmp_literal("-2", "-10"), Ordering::Greater);
        assert_eq!(cmp_literal("-0", "0e5"), Ordering::Equal);
    }
}
