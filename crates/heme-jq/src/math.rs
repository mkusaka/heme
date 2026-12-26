//! The numeric builtins.
use crate::eval::{R, fail};
use heme_math::jq::{self, elem_ldexp};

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
        Op::Cbrt => Some(jq::libm_cbrt),
        Op::Log => Some(heme_math::ln),
        Op::Log2 => Some(heme_math::log2),
        Op::Log10 => Some(heme_math::log10),
        Op::Exp => Some(|x| jq::sp_exp(x, 0.0)),
        Op::Exp2 => Some(heme_math::exp2),
        Op::Sin => Some(heme_math::sin),
        Op::Cos => Some(heme_math::cos),
        Op::Tan => Some(heme_math::tan),
        Op::Asin => Some(heme_math::asin),
        Op::Acos => Some(heme_math::acos),
        Op::Atan => Some(heme_math::atan),
        _ => None,
    };
    if let Some(f) = basic {
        return match v.as_f64() {
            Some(x) => Ok(Value::Num(f(x))),
            None => fail(format!("{} number required", v.describe())),
        };
    }
    let f: fn(f64) -> f64 = match op {
        Op::Frexp => return Ok(pair(jq::elem_frexp(number(v)?))),
        Op::Modf => return Ok(pair(jq::elem_modf(number(v)?))),
        Op::LgammaR => {
            let x = number(v)?;
            return Ok(pair((jq::sp_lgamma(x), jq::sp_gamma_sign(x))));
        }
        Op::Acosh => jq::elem_acosh,
        Op::Asinh => jq::elem_asinh,
        Op::Atanh => jq::elem_atanh,
        Op::Cosh => heme_math::cosh,
        Op::Sinh => heme_math::sinh,
        Op::Tanh => heme_math::tanh,
        Op::Exp10 => jq::elem_exp10,
        Op::Expm1 => heme_math::expm1,
        Op::Log1p => heme_math::log1p,
        Op::Logb => jq::elem_logb,
        Op::Nearbyint | Op::Rint => f64::round_ties_even,
        Op::Significand => jq::elem_significand,
        Op::Erf => heme_math::erf,
        Op::Erfc => heme_math::erfc,
        Op::Gamma | Op::Lgamma => jq::sp_lgamma,
        Op::Tgamma => jq::sp_tgamma,
        Op::J0 => jq::sp_j0,
        Op::J1 => jq::sp_j1,
        Op::Y0 => jq::sp_y0,
        Op::Y1 => jq::sp_y1,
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
        Op::Pow => heme_math::pow(x, y),
        Op::Atan2 => heme_math::atan2(x, y),
        Op::Hypot => heme_math::hypot(x, y),
        Op::Fmax => x.max(y),
        Op::Fmin => x.min(y),
        Op::Fmod => x % y,
        Op::Jn => jq::sp_jn(x, y),
        Op::Yn => jq::sp_yn(x, y),
        Op::Ldexp => elem_ldexp(x, int(y, i64::from(i32::MIN))),
        Op::Scalbln => elem_ldexp(x, int(y, i64::MIN)),
        Op::Scalb => jq::elem_scalb(x, y),
        Op::Nextafter | Op::Nexttoward => jq::elem_nextafter(x, y),
        Op::Copysign => x.copysign(y),
        Op::Drem | Op::Remainder => jq::elem_remainder(x, y),
        Op::Fdim => jq::elem_fdim(x, y),
        op => return fail(format!("{}/2 is not implemented", op.name())),
    }))
}

pub fn fma(a: &Value, b: &Value, c: &Value) -> R<Value> {
    let (a, b, c) = (number(a)?, number(b)?, number(c)?);
    Ok(Value::Num(a.mul_add(b, c)))
}
