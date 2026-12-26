//! AWK values.

use crate::bstr::Str;
use crate::num;

/// 16 bytes, so registers, globals and array entries stay compact.
#[derive(Clone, Default)]
pub enum Value {
    #[default]
    Uninit,
    Num(f64),
    Str(Str),
    /// Text from input. It compares as a number when it looks like one, which is checked
    /// on use rather than on creation.
    Input(Str),
}

impl Value {
    pub fn str(s: &[u8]) -> Value {
        Value::Str(Str::new(s))
    }

    pub fn input(s: &[u8]) -> Value {
        Value::Input(Str::new(s))
    }

    pub fn num(&self) -> f64 {
        match self {
            Value::Num(x) => *x,
            Value::Uninit => 0.0,
            Value::Str(s) | Value::Input(s) => num::to_num(s.as_bytes()),
        }
    }
}

/// A borrowed value, ready to be compared or tested.
#[derive(Clone, Copy)]
pub enum View<'a> {
    Uninit,
    Num(f64),
    Str(&'a [u8]),
    Input(&'a [u8]),
}

impl<'a> From<&'a Value> for View<'a> {
    fn from(v: &'a Value) -> View<'a> {
        match v {
            Value::Uninit => View::Uninit,
            Value::Num(x) => View::Num(*x),
            Value::Str(s) => View::Str(s.as_bytes()),
            Value::Input(s) => View::Input(s.as_bytes()),
        }
    }
}

impl<'a> View<'a> {
    /// Resolves input text to a number if it looks like one.
    fn classify(self) -> View<'a> {
        match self {
            View::Input(s) => {
                let p = num::parse(s);
                if p.strnum {
                    View::Num(p.val)
                } else {
                    View::Str(s)
                }
            }
            v => v,
        }
    }

    pub fn truthy(self) -> bool {
        match self.classify() {
            View::Uninit => false,
            // NaN is true.
            View::Num(x) => x != 0.0,
            View::Str(s) | View::Input(s) => !s.is_empty(),
        }
    }

    pub fn is_numeric_looking(self) -> Option<f64> {
        match self.classify() {
            View::Num(x) => Some(x),
            _ => None,
        }
    }
}

/// How two values order: numerically when neither is a plain string.
pub enum Pair<'a> {
    Nums(f64, f64),
    Texts(Side<'a>, Side<'a>),
}

/// One side of a string comparison; numbers still need `CONVFMT`.
pub enum Side<'a> {
    Text(&'a [u8]),
    Num(f64),
}

pub fn pair<'a>(a: View<'a>, b: View<'a>) -> Pair<'a> {
    let (ca, cb) = (a.classify(), b.classify());
    let num = |v| match v {
        View::Uninit => Some(0.0),
        View::Num(x) => Some(x),
        _ => None,
    };
    if let (Some(x), Some(y)) = (num(ca), num(cb)) {
        return Pair::Nums(x, y);
    }
    // Numeric-looking input compares by its original text here.
    let side = |v| match v {
        View::Uninit => Side::Text(&[]),
        View::Num(x) => Side::Num(x),
        View::Str(s) | View::Input(s) => Side::Text(s),
    };
    Pair::Texts(side(a), side(b))
}
