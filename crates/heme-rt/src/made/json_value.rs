//! Translated from `std.json.Value`.
use crate::json::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json/value.blood
impl Value {
    /// Parses `v` as a finite IEEE-754 `f64` when `v` is `Value.Number`, else `.None`.
    #[inline]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(value) => rt::json::decode::<f64>(&value.text).ok(),
            Value::Null
            | Value::Bool(..)
            | Value::Str(..)
            | Value::List(..)
            | Value::Object { .. } => None,
        }
    }
}

// std/json/value.blood
impl Value {
    /// Returns an owned copy of the string when `v` is `Value.Str`, else `.None`.
    #[inline]
    pub fn as_str(&self) -> Option<Str> {
        match self {
            Value::Str(value) => Some(rt::owned(&value)),
            Value::Null
            | Value::Bool(..)
            | Value::Number(..)
            | Value::List(..)
            | Value::Object { .. } => None,
        }
    }
}

// std/json/value.blood
impl Value {
    /// Borrows the string without cloning when `v` is `Value.Str`, else `.None` (matching
    /// [[std.json.Value.as_str]]).
    pub fn as_str_view(&self) -> Option<&str> {
        match self {
            Value::Str(value) => Some(value),
            Value::Null
            | Value::Bool(..)
            | Value::Number(..)
            | Value::List(..)
            | Value::Object { .. } => None,
        }
    }
}

// std/json/dom.blood
impl Value {
    pub fn at(&self, i: u64) -> Result<Value, NotFound> {
        match self {
            Value::List(items) => {
                if i < items.len() as u64 {
                    Ok(items[i as usize].clone())
                } else {
                    Err(NotFound {})
                }
            }
            Value::Null
            | Value::Bool(..)
            | Value::Number(..)
            | Value::Str(..)
            | Value::Object { .. } => Err(NotFound {}),
        }
    }
}

// std/json/dom.blood
impl Value {
    pub fn get(&self, key: &str) -> Result<Value, NotFound> {
        match self {
            Value::Object { keys, values } => Ok({
                let mut i: u64 = (keys.len() as u64).min(values.len() as u64);
                loop {
                    if i == 0 {
                        return Err(NotFound {});
                    } else if keys[(i - 1) as usize] == *key {
                        break values[(i - 1) as usize].clone();
                    } else {
                        {
                            i = i - 1;
                            continue;
                        };
                    }
                }
            }),
            Value::Null
            | Value::Bool(..)
            | Value::Number(..)
            | Value::Str(..)
            | Value::List(..) => Err(NotFound {}),
        }
    }
}

// std/json/value.blood
impl Value {
    /// True iff `v` is `Value.Object`.
    #[inline]
    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object { .. })
    }
}

// std/json/value.blood
impl Value {
    /// True iff `v` is `Value.Str`.
    #[inline]
    pub fn is_str(&self) -> bool {
        matches!(self, Value::Str(..))
    }
}
