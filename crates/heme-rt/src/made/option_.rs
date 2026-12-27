//! Translated from `std.option_`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/option.blood
/// Replace `o` with `None` and return its previous value, leaving a linear slot empty.
#[inline]
pub fn take<T>(o: &mut Option<T>) -> Option<T> {
    std::mem::replace(o, None)
}

// std/option.blood
pub fn get<T>(o: Option<T>) -> Result<T, NotFound> {
    match o {
        Some(value) => Ok(value),
        None => Err(NotFound {}),
    }
}
