//! The numeric builtins.
use crate::eval::{R, fail};
use crate::libm::{self, elem_ldexp};
use crate::ops::Op;
use crate::value::Value;

fn number(v: &Value) -> R<f64> {
    v.as_f64().map_or_else(
        || fail(format!("{} ({}) number required", v.kind(), v.to_json())),
        Ok,
    )
}

fn pair((a, b): (f64, f64)) -> Value {
    Value::arr(vec![Value::Num(a), Value::Num(b)])
}

pub fn unary(op: Op, v: &Value) -> R<Value> {
    // These quote a clipped value in their errors, the rest quote all of it.
    let basic: Option<fn(f64) -> f64> = match op {
        Op::Floor => Some(f64::floor),
        Op::Ceil => Some(f64::ceil),
        Op::Round => Some(f64::round),
        Op::Fabs => Some(f64::abs),
        Op::Trunc => Some(f64::trunc),
        Op::Sqrt => Some(f64::sqrt),
        Op::Cbrt => Some(libm::libm_cbrt),
        Op::Log => Some(libm::ln),
        Op::Log2 => Some(libm::log2),
        Op::Log10 => Some(libm::log10),
        Op::Exp => Some(|x| libm::sp_exp(x, 0.0)),
        Op::Exp2 => Some(libm::exp2),
        Op::Sin => Some(libm::sin),
        Op::Cos => Some(libm::cos),
        Op::Tan => Some(libm::tan),
        Op::Asin => Some(libm::asin),
        Op::Acos => Some(libm::acos),
        Op::Atan => Some(libm::atan),
        _ => None,
    };
    if let Some(f) = basic {
        return match v.as_f64() {
            Some(x) => Ok(Value::Num(f(x))),
            None => fail(format!("{} number required", v.describe())),
        };
    }
    let f: fn(f64) -> f64 = match op {
        Op::Frexp => return Ok(pair(libm::elem_frexp(number(v)?))),
        Op::Modf => return Ok(pair(libm::elem_modf(number(v)?))),
        Op::LgammaR => {
            let x = number(v)?;
            return Ok(pair((libm::sp_lgamma(x), libm::sp_gamma_sign(x))));
        }
        Op::Acosh => libm::elem_acosh,
        Op::Asinh => libm::elem_asinh,
        Op::Atanh => libm::elem_atanh,
        Op::Cosh => libm::cosh,
        Op::Sinh => libm::sinh,
        Op::Tanh => libm::tanh,
        Op::Exp10 => libm::elem_exp10,
        Op::Expm1 => libm::expm1,
        Op::Log1p => libm::log1p,
        Op::Logb => libm::elem_logb,
        Op::Nearbyint | Op::Rint => f64::round_ties_even,
        Op::Significand => libm::elem_significand,
        Op::Erf => libm::erf,
        Op::Erfc => libm::erfc,
        Op::Gamma | Op::Lgamma => libm::sp_lgamma,
        Op::Tgamma => libm::sp_tgamma,
        Op::J0 => libm::sp_j0,
        Op::J1 => libm::sp_j1,
        Op::Y0 => libm::sp_y0,
        Op::Y1 => libm::sp_y1,
        op => return fail(format!("{}/0 is not implemented", op.name())),
    };
    Ok(Value::Num(f(number(v)?)))
}

/// C casts on x86-64 turn whatever does not fit into the minimum.
fn int(x: f64, min: i64) -> i64 {
    let lo = min as f64;
    if x >= lo && x < -lo { x as i64 } else { min }
}

pub fn binary(op: Op, a: &Value, b: &Value) -> R<Value> {
    let (x, y) = (number(a)?, number(b)?);
    Ok(Value::Num(match op {
        Op::Pow => libm::pow(x, y),
        Op::Atan2 => libm::atan2(x, y),
        Op::Hypot => libm::hypot(x, y),
        Op::Fmax => x.max(y),
        Op::Fmin => x.min(y),
        Op::Fmod => x % y,
        Op::Jn => libm::sp_jn(x, y),
        Op::Yn => libm::sp_yn(x, y),
        Op::Ldexp => elem_ldexp(x, int(y, i64::from(i32::MIN))),
        Op::Scalbln => elem_ldexp(x, int(y, i64::MIN)),
        Op::Scalb => libm::elem_scalb(x, y),
        Op::Nextafter | Op::Nexttoward => libm::elem_nextafter(x, y),
        Op::Copysign => x.copysign(y),
        Op::Drem | Op::Remainder => libm::elem_remainder(x, y),
        Op::Fdim => libm::elem_fdim(x, y),
        op => return fail(format!("{}/2 is not implemented", op.name())),
    }))
}

pub fn fma(a: &Value, b: &Value, c: &Value) -> R<Value> {
    let (a, b, c) = (number(a)?, number(b)?, number(c)?);
    Ok(Value::Num(a.mul_add(b, c)))
}
