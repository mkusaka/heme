//! `apps/bjq/builtins/elementary.blood`.
use crate::*;

// ---------------------------------------------------------------- elementary float functions
//
// The jq 1.7.1 float family that std.f64 does not provide (sinh, cosh, tanh, expm1, log1p,
// copysign, round_ties_even for nearbyint/rint, and fma delegate directly to std.f64): inverse
// hyperbolic, exp10/logb, frexp/ldexp and their scaled twins, significand, nextafter/nexttoward,
// fdim, and remainder/drem.
//
// extra_unary answers a Value because frexp and modf answer the two-element array jq
// prints (8|frexp is [0.5,4]), while the rest answer a number. Binary helpers answer a bare
// f64; fma is separate because it takes three numbers.
//
// The oracle is Ubuntu's jq 1.7.1 (glibc libm). pow10 is the one stub: jq compiles it and then
// refuses at run time with "pow10/0 not found at build time", so this file fails the same way
// instead of inventing exp10 under another name.
pub(crate) const ELEM_MANT: u64 = 4_503_599_627_370_495;

pub(crate) const ELEM_HIDDEN: u64 = 4_503_599_627_370_496;

pub(crate) const ELEM_SIGN: u64 = 9_223_372_036_854_775_808;

pub(crate) const ELEM_LN2: f64 = 0.6931471805599453094172321214581766;

/// A non-allocating NaN with the quiet bit set, the value every domain error here answers.
#[inline]
pub(crate) fn elem_nan() -> f64 {
    f64::NAN
}

/// The two-element array jq prints for frexp/modf: both halves are computed numbers, so an
/// infinity is clamped to DBL_MAX and a NaN prints as null exactly like every other number.
pub(crate) fn elem_pair(a: f64, b: f64) -> Value {
    let mut items: Vec<Value> = Vec::new();
    items.push_grown(number_of(a));
    items.push_grown(number_of(b));
    list_of(items)
}

/// C frexp: x = m * 2^e with |m| in [0.5, 1), exact by moving the biased exponent. Zero keeps
/// its sign and exponent 0; NaN and both infinities answer (x, 0), as glibc does.
pub(crate) fn elem_frexp(x: f64) -> (f64, f64) {
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52u64) & 0x7ff;
    if e == 0x7ff {
        return (x, 0.0);
    }
    if (u << 1u64) == 0 {
        return (x, 0.0);
    }
    let sign: u64 = u & ELEM_SIGN;
    if e != 0 {
        // Normal: 1.f * 2^(e-1023) becomes 0.5 * 1.f * 2^(e-1022).
        let frac: u64 = sign | (0x3feu64 << 52u64) | (u & ELEM_MANT);
        return (f64::from_bits(frac), (e as i64 - 1022) as f64);
    }
    // Subnormal: normalise the fraction, then the same 0.5 exponent shift.
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    let frac: u64 = sign | (0x3feu64 << 52u64) | ((mant << (52 - p)) & ELEM_MANT);
    (f64::from_bits(frac), (p as i64 - 1073) as f64)
}

/// C modf: the fractional part first and the integral part second, both signed like x
/// (3.7 is [0.7000000000000002,3]). Infinities answer a signed zero and the infinity.
pub(crate) fn elem_modf(x: f64) -> (f64, f64) {
    if x.is_nan() {
        return (x, x);
    }
    if x.is_infinite() {
        return (0.0f64.copysign(x), x);
    }
    if x == 0.0 {
        return (x, x);
    }
    let whole: f64 = x.trunc();
    ((x - whole).copysign(x), whole)
}

/// C logb: the unbiased exponent of x as a number, so 8 is 3 and 1e-310 is -1030. Zero answers
/// -inf and NaN/infinity pass through.
pub(crate) fn elem_logb(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return x.abs();
    }
    if x == 0.0 {
        return -1.0 / 0.0;
    }
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52u64) & 0x7ff;
    if e != 0 {
        return (e as i64 - 1023) as f64;
    }
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    p as f64 - 1074.0
}

/// C significand: x scaled to [1, 2) (or (-2, -1]), i.e. frexp(x).0 * 2. Exact for every
/// finite non-zero, and zero/infinity/NaN pass through.
pub(crate) fn elem_significand(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let (frac, _) = elem_frexp(x);
    frac * 2.0
}

/// acosh(x): log1p(t + sqrt(t*(t+2))) near 1 (no cancellation in x - 1), the plain
/// ln(x + sqrt(x^2-1)) above 2, and ln(x) + ln 2 once x^2 would overflow.
pub(crate) fn elem_acosh(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x < 1.0 {
        return elem_nan();
    }
    if x.is_infinite() {
        return x;
    }
    if x == 1.0 {
        return 0.0;
    }
    if x < 2.0 {
        let t: f64 = x - 1.0;
        return rt::math::log1p(t + (t * (t + 2.0)).sqrt());
    }
    if x > 1.0e154 {
        return rt::math::ln(x) + ELEM_LN2;
    }
    rt::math::ln(x + (x * x - 1.0).sqrt())
}

/// asinh(x): odd, log1p(a + a^2/(1+sqrt(1+a^2))) for small a, ln(a + sqrt(a^2+1)) above, and
/// ln(a) + ln 2 where a^2 would overflow.
pub(crate) fn elem_asinh(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = x.abs();
    let r: f64 = if a < 0.5 {
        rt::math::log1p(a + (a * a) / (1.0 + (1.0 + a * a).sqrt()))
    } else if a > 1.0e154 {
        rt::math::ln(a) + ELEM_LN2
    } else {
        rt::math::ln(a + (a * a + 1.0).sqrt())
    };
    r.copysign(x)
}

/// atanh(x): 0.5*log1p(2a/(1-a)) for |x| < 1, which keeps every digit near zero, +/-inf at
/// +/-1, and NaN outside the domain.
pub(crate) fn elem_atanh(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 1.0 {
        return 1.0 / 0.0;
    }
    if x == -1.0 {
        return -1.0 / 0.0;
    }
    if x.abs() > 1.0 {
        return elem_nan();
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = x.abs();
    let r: f64 = 0.5 * rt::math::log1p((2.0 * a) / (1.0 - a));
    r.copysign(x)
}

/// Split ln(10) so the exponent error does not grow with |x|.
pub(crate) fn elem_exp10(x: f64) -> f64 {
    if x > 309.0 {
        return 1.0 / 0.0;
    }
    if x < -324.0 {
        return 0.0;
    }
    let (h, l) = sp_mul(x, 0.0, 2.302585092994046, -2.1707562233822494e-16);
    sp_exp(h, l)
}

/// x * 2^n exactly, with one correctly-rounded step when the answer is subnormal. Normal
/// shifts move the biased exponent through the bit pattern; a subnormal input is first lifted
/// by 2^52 (exact) so the normal path handles it. Out-of-range n saturates to 0/infinity.
pub(crate) fn elem_ldexp(x: f64, n: i64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.is_infinite() {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if n > 2100 {
        return (1.0_f64 / 0.0).copysign(x);
    }
    if n < -2200 {
        return 0.0 * x;
    }
    let u: u64 = x.to_bits();
    let sign: u64 = u & ELEM_SIGN;
    let e: u64 = (u >> 52u64) & 0x7ff;
    if e == 0 {
        // Subnormal: multiply by 2^52 exactly, then spend 52 of the exponent.
        return elem_ldexp(x * 4_503_599_627_370_496.0, n - 52);
    }
    let target: i64 = e as i64 + n;
    if target >= 0x7ff {
        if sign != 0 {
            return -1.0 / 0.0;
        }
        return 1.0 / 0.0;
    }
    if target >= 1 {
        let bits: u64 = sign | ((target as u64) << 52u64) | (u & ELEM_MANT);
        return f64::from_bits(bits);
    }
    // target <= 0: the result is subnormal. shift is how far the 53-bit significand moves down
    // past the 2^-1074 quantum; round the dropped bits to nearest, ties to even.
    let shift: i64 = 1 - target;
    if shift >= 54 {
        return 0.0 * x;
    }
    let full: u64 = (u & ELEM_MANT) | ELEM_HIDDEN;
    let sh: u64 = shift as u64;
    let kept: u64 = full >> sh;
    let rem: u64 = full & ((1u64 << sh) - 1);
    let half: u64 = 1u64 << (sh - 1);
    let rounded: u64 = if rem > half || (rem == half && (kept & 1) == 1) {
        kept + 1
    } else {
        kept
    };
    f64::from_bits(sign | rounded)
}

/// jq's ldexp passes its second number through a C (int) cast, so Ubuntu x86-64's cvttsd2si
/// answers INT_MIN for NaN and every out-of-range value (ldexp(1;1e11) is 0).
pub(crate) fn elem_int32(x: f64) -> i32 {
    if x.is_nan() {
        return -2_147_483_647 - 1;
    }
    if x >= 2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    if x < -2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    x as i32
}

/// The same C cast at long width for scalbln; x86-64 cvttsd2si gives LONG_MIN when the value
/// does not fit or is NaN.
pub(crate) fn elem_int64(x: f64) -> i64 {
    if x.is_nan() {
        return -9_223_372_036_854_775_807 - 1;
    }
    if x >= 9_223_372_036_854_775_808.0 {
        return -9_223_372_036_854_775_807 - 1;
    }
    if x < -9_223_372_036_854_775_808.0 {
        return -9_223_372_036_854_775_807 - 1;
    }
    x as i64
}

/// C nextafter: the adjacent double toward y, by stepping the magnitude bits. Equal values
/// (including 0 and -0) answer y; zero moves to the smallest subnormal with y's sign.
/// nexttoward is the same function here because jq has only 64-bit numbers.
pub(crate) fn elem_nextafter(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return elem_nan();
    }
    if x == y {
        return y;
    }
    let ux: u64 = x.to_bits();
    if x == 0.0 {
        return f64::from_bits((y.to_bits() & ELEM_SIGN) | 1);
    }
    let up: bool = (x < y) == ((ux & ELEM_SIGN) == 0);
    if up {
        f64::from_bits(ux + 1)
    } else {
        f64::from_bits(ux - 1)
    }
}

/// C scalb(x, n): x * 2^n for integral n, NaN for a fractional n, and the scale handled before
/// any integer cast so huge integral n answers 0/infinity rather than 0.
pub(crate) fn elem_scalb(x: f64, n: f64) -> f64 {
    if x.is_nan() || n.is_nan() {
        return elem_nan();
    }
    if n == 0.0 {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if x.is_infinite() {
        return x;
    }
    if n >= 2_147_483_648.0 {
        if x > 0.0 {
            return 1.0 / 0.0;
        }
        return -1.0 / 0.0;
    }
    if n < -2_147_483_648.0 {
        return 0.0 * x;
    }
    if n.trunc() != n {
        return elem_nan();
    }
    elem_ldexp(x, elem_int32(n) as i64)
}

/// C fdim(x, y): x - y when positive, otherwise +0; a NaN operand answers NaN.
pub(crate) fn elem_fdim(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return elem_nan();
    }
    if x > y {
        return x - y;
    }
    0.0
}

/// Decompose a finite non-zero a as m * 2^e with a 53-bit normalised m.
pub(crate) fn elem_decompose(a: f64) -> (u64, i64) {
    let u: u64 = a.to_bits();
    let e: u64 = (u >> 52u64) & 0x7ff;
    let mant: u64 = u & ELEM_MANT;
    if e != 0 {
        return (mant | ELEM_HIDDEN, e as i64 - 1075);
    }
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    (mant << (52 - p), p as i64 - 1126)
}

/// IEEE remainder (drem is its historical name): x - n*y for the nearest integer n, ties to
/// even. The quotient is formed by long division on the 53-bit significands, so the answer is
/// exact even when x/y overflows or x - trunc(x/y)*y would lose every low bit.
pub(crate) fn elem_remainder(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return elem_nan();
    }
    if x.is_infinite() || y == 0.0 {
        return elem_nan();
    }
    if y.is_infinite() {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let ax: f64 = x.abs();
    let ay: f64 = y.abs();
    let (mx, ex) = elem_decompose(ax);
    let (my, ey) = elem_decompose(ay);
    if ex < ey {
        let d: i64 = ey - ex;
        if d >= 2 {
            return x;
        }
        // One exponent apart: 2|x| against |y| is mx against my.
        if mx <= my {
            return x;
        }
        let diff: u64 = (my << 1u64) - mx;
        let v: f64 = elem_ldexp(diff as f64, ex);
        if (x.to_bits() & ELEM_SIGN) != 0 {
            return v;
        }
        return -v;
    }
    if ex == ey {
        if mx == my {
            return 0.0 * x;
        }
        if mx < my {
            // 2|x| against |y| is 2*mx against my; a tie rounds to the even quotient 0.
            if (mx << 1u64) <= my {
                return x;
            }
            let diff: u64 = my - mx;
            let v: f64 = elem_ldexp(diff as f64, ex);
            if (x.to_bits() & ELEM_SIGN) != 0 {
                return v;
            }
            return -v;
        }
    }
    let mut rem: u64 = mx;
    let mut parity: u64 = 0;
    if rem >= my {
        rem -= my;
        parity = 1;
    }
    let steps: u64 = (ex - ey) as u64;
    let mut i: u64 = 0;
    while i < steps {
        rem = rem << 1u64;
        parity = 0;
        if rem >= my {
            rem -= my;
            parity = 1;
        }
        i += 1;
    }
    let twice: u64 = rem << 1u64;
    let round_up: bool = twice > my || (twice == my && parity == 1);
    let mag: u64 = if round_up { my - rem } else { rem };
    let r: f64 = elem_ldexp(mag as f64, ey);
    let negative: bool = ((x.to_bits() & ELEM_SIGN) != 0) != round_up;
    if negative {
        return -r;
    }
    r
}

/// x*y as an unevaluated hi+lo pair (Dekker), scaling one large operand by 2^-537 and the
/// other by 2^537 first so the split constant cannot overflow when the product itself is finite
/// (fma(1e308;1e-308;-1)).
pub(crate) fn elem_two_prod(a: f64, b: f64) -> (f64, f64) {
    let mut aa: f64 = a;
    let mut bb: f64 = b;
    let big: f64 = f64::from_bits(0x7c90_0000_0000_0000);
    if aa.abs() > big {
        aa = aa * f64::from_bits(0x1e60_0000_0000_0000);
        bb = bb * f64::from_bits(0x6180_0000_0000_0000);
    } else if bb.abs() > big {
        bb = bb * f64::from_bits(0x1e60_0000_0000_0000);
        aa = aa * f64::from_bits(0x6180_0000_0000_0000);
    }
    let p: f64 = aa * bb;
    let ca: f64 = aa * 134_217_729.0;
    let ahi: f64 = ca - (ca - aa);
    let alo: f64 = aa - ahi;
    let cb: f64 = bb * 134_217_729.0;
    let bhi: f64 = cb - (cb - bb);
    let blo: f64 = bb - bhi;
    let err: f64 = ((ahi * bhi - p) + ahi * blo + alo * bhi) + alo * blo;
    (p, err)
}

/// The error-free a+b pair (Knuth's TwoSum).
pub(crate) fn elem_two_sum(a: f64, b: f64) -> (f64, f64) {
    let s: f64 = a + b;
    let bb: f64 = s - a;
    let err: f64 = (a - (s - bb)) + (b - bb);
    (s, err)
}

/// The unary elementary builtins: each takes the input number jq already checked and answers
/// the value to push. frexp/modf answer a JSON array; every other arm a number. pow10 is jq's
/// stub and fails the way jq 1.7.1 does.
pub(crate) fn extra_unary(op: Builtin, x: f64) -> Result<Value, Fault> {
    if matches!(op, Builtin::Frexp) {
        let (frac, exponent) = elem_frexp(x);
        return Ok(elem_pair(frac, exponent));
    }
    if matches!(op, Builtin::Modf) {
        let (frac, whole) = elem_modf(x);
        return Ok(elem_pair(frac, whole));
    }
    let answer: f64 = match op {
        Builtin::Acosh => elem_acosh(x),
        Builtin::Asinh => elem_asinh(x),
        Builtin::Atanh => elem_atanh(x),
        Builtin::Cosh => rt::math::cosh(x),
        Builtin::Sinh => rt::math::sinh(x),
        Builtin::Tanh => rt::math::tanh(x),
        Builtin::Exp10 => elem_exp10(x),
        Builtin::Expm1 => rt::math::expm1(x),
        Builtin::Log1p => rt::math::log1p(x),
        Builtin::Logb => elem_logb(x),
        Builtin::Nearbyint => rt::f64_::round_ties_even(x),
        Builtin::Rint => rt::f64_::round_ties_even(x),
        Builtin::Significand => elem_significand(x),
        other => {
            return Err(runtime(&rt::text(&[
                &"internal: unsupported unary elementary builtin '",
                &builtin_name(other),
                &"'",
            ])));
        }
    };
    Ok(number_of(answer))
}

/// The two-number elementary builtins. fma is separate in fma_value because it takes three numbers.
pub(crate) fn extra_binary(op: Builtin, x: f64, y: f64) -> Result<f64, Fault> {
    match op {
        Builtin::Ldexp => Ok(elem_ldexp(x, elem_int32(y) as i64)),
        Builtin::Nextafter => Ok(elem_nextafter(x, y)),
        Builtin::Nexttoward => Ok(elem_nextafter(x, y)),
        Builtin::Scalb => Ok(elem_scalb(x, y)),
        Builtin::Scalbln => Ok(elem_ldexp(x, elem_int64(y))),
        Builtin::Copysign => Ok(x.copysign(y)),
        Builtin::Drem => Ok(elem_remainder(x, y)),
        Builtin::Remainder => Ok(elem_remainder(x, y)),
        Builtin::Fdim => Ok(elem_fdim(x, y)),
        other => Err(runtime(&rt::text(&[
            &"internal: unsupported binary elementary builtin '",
            &builtin_name(other),
            &"'",
        ]))),
    }
}

pub(crate) fn fma_value(x: &Value, y: &Value, z: &Value) -> Result<Value, Fault> {
    ensure_number(x)?;
    ensure_number(y)?;
    ensure_number(z)?;
    Ok(number_of(as_f64(x).mul_add(as_f64(y), as_f64(z))))
}
