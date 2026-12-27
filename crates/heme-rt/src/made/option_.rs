//! Translated from `std.option_`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/option.blood
pub fn get<T>(o: Option<T>) -> Result<T, NotFound> {
    match o {
        Some(value) => Ok(value),
        None => Err(NotFound {}),
    }
}
