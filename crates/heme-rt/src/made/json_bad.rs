//! Translated from `std.json.Bad`.
use crate::json::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/json.blood
impl Bad {
    /// One-line human-readable summary of `b` naming `field` (when set), `expected`, `found`, and `at`.
    pub fn format(&self) -> Str {
        match &self.field {
            None => rt::text(&[
                &"expected ",
                &self.expected,
                &", found ",
                &self.found,
                &" at byte ",
                &self.at,
            ]),
            Some(f) => rt::text(&[
                &"field `",
                &f,
                &"`: expected ",
                &self.expected,
                &", found ",
                &self.found,
                &" at byte ",
                &self.at,
            ]),
        }
    }
}
