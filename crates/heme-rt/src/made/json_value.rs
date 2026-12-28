//! Translated from `std.json.Value`.
use crate::json::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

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
