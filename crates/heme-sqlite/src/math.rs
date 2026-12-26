//! SQL math functions. Blood has them, but the bundled SQLite is compiled without
//! `SQLITE_ENABLE_MATH_FUNCTIONS`, so they are registered here with the semantics of SQLite's own.
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, Result};
use std::f64::consts::PI;

/// A numeric argument. Text counts only when all of it is a number.
fn number(v: ValueRef) -> Option<Value> {
    match v {
        ValueRef::Integer(i) => Some(Value::Integer(i)),
        ValueRef::Real(r) => Some(Value::Real(r)),
        ValueRef::Text(t) => {
            let t = std::str::from_utf8(t).ok()?.trim_ascii();
            // Rust also reads "inf" and "nan", which are not SQL numbers.
            if t.bytes()
                .any(|b| b.is_ascii_alphabetic() && !b.eq_ignore_ascii_case(&b'e'))
            {
                return None;
            }
            let int = t.parse().map(Value::Integer);
            int.or_else(|_| t.parse().map(Value::Real)).ok()
        }
        _ => None,
    }
}

fn real(c: &Context, i: usize) -> Option<f64> {
    match number(c.get_raw(i))? {
        Value::Integer(i) => Some(i as f64),
        Value::Real(r) => Some(r),
        _ => None,
    }
}

/// NaN is NULL in SQL.
fn answer(x: Option<f64>) -> Option<f64> {
    x.filter(|v| !v.is_nan())
}

type Table<F> = &'static [(&'static str, F)];
type Unary = fn(f64) -> f64;
type Binary = fn(f64, f64) -> f64;

const UNARY: Table<Unary> = &[
    ("acos", f64::acos),
    ("acosh", |x| {
        // SAFETY: libm functions have no preconditions.
        unsafe { acosh(x) }
    }),
    ("asin", f64::asin),
    ("asinh", |x| {
        // SAFETY: libm functions have no preconditions.
        unsafe { asinh(x) }
    }),
    ("atan", f64::atan),
    ("atanh", |x| {
        // SAFETY: libm functions have no preconditions.
        unsafe { atanh(x) }
    }),
    ("cos", f64::cos),
    ("cosh", f64::cosh),
    ("degrees", |x| x * (180.0 / PI)),
    ("exp", f64::exp),
    ("radians", |x| x * (PI / 180.0)),
    ("sin", f64::sin),
    ("sinh", f64::sinh),
    ("sqrt", f64::sqrt),
    ("tan", f64::tan),
    ("tanh", f64::tanh),
];

// Rust computes the inverse hyperbolic functions itself, with different last digits.
unsafe extern "C" {
    fn acosh(x: f64) -> f64;
    fn asinh(x: f64) -> f64;
    fn atanh(x: f64) -> f64;
}

const BINARY: Table<Binary> = &[
    ("atan2", f64::atan2),
    ("mod", |a, b| a % b),
    ("pow", f64::powf),
    ("power", f64::powf),
];

/// These keep integers as they are.
const ROUNDING: Table<Unary> = &[
    ("ceil", f64::ceil),
    ("ceiling", f64::ceil),
    ("floor", f64::floor),
    ("trunc", f64::trunc),
];

/// Logarithms are NULL for arguments that are not positive.
const LOGARITHMS: Table<Unary> = &[
    ("ln", f64::ln),
    ("log", f64::log10),
    ("log10", f64::log10),
    ("log2", f64::log2),
];

pub fn register(db: &Connection) -> Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    for (name, f) in UNARY {
        db.create_scalar_function(*name, 1, flags, move |c| Ok(answer(real(c, 0).map(f))))?;
    }
    for (name, f) in BINARY {
        db.create_scalar_function(*name, 2, flags, move |c| {
            Ok(answer(real(c, 0).zip(real(c, 1)).map(|(a, b)| f(a, b))))
        })?;
    }
    for (name, f) in ROUNDING {
        db.create_scalar_function(*name, 1, flags, move |c| {
            Ok(number(c.get_raw(0)).map(|v| match v {
                Value::Real(r) => Value::Real(f(r)),
                v => v,
            }))
        })?;
    }
    for (name, f) in LOGARITHMS {
        db.create_scalar_function(*name, 1, flags, move |c| {
            Ok(answer(real(c, 0).filter(|x| *x > 0.0).map(f)))
        })?;
    }
    db.create_scalar_function("log", 2, flags, |c| {
        let base = real(c, 0).filter(|b| *b > 0.0).map(f64::ln);
        let x = real(c, 1).filter(|x| *x > 0.0).map(f64::ln);
        Ok(answer(base.filter(|b| *b > 0.0).zip(x).map(|(b, x)| x / b)))
    })?;
    db.create_scalar_function("pi", 0, flags, |_| Ok(PI))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(expr: &str) -> Value {
        let db = Connection::open_in_memory().unwrap();
        register(&db).unwrap();
        db.query_row(&format!("SELECT {expr}"), [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn domain_errors_and_non_numbers_are_null() {
        for e in [
            "sqrt(-1)",
            "acos(2)",
            "ln(0)",
            "log(-1)",
            "log(1,5)",
            "log(-2,4)",
            "mod(1,0)",
            "sqrt('x')",
            "sqrt('inf')",
            "sqrt(NULL)",
            "sqrt(x'34')",
            "acosh(0.5)",
        ] {
            assert_eq!(eval(e), Value::Null, "{e}");
        }
    }

    #[test]
    fn values_and_types() {
        assert_eq!(eval("ceil(3)"), Value::Integer(3));
        assert_eq!(eval("ceil(2.1)"), Value::Real(3.0));
        assert_eq!(eval("trunc(-1.7)"), Value::Real(-1.0));
        assert_eq!(eval("log(2, 8)"), Value::Real(3.0));
        assert_eq!(eval("log(1000)"), Value::Real(3.0));
        assert_eq!(eval("sqrt(' 4 ')"), Value::Real(2.0));
        assert_eq!(eval("mod(5, 3)"), Value::Real(2.0));
    }
}
