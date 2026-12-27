//! `std.Map`, `std.Set` and `std.Hash`: entries in the order of insertion, and beside them a table
//! of their positions.
//!
//! Translated from `std/map.blood` and `std/map/{table,writes,ops}.blood`. Where a Blood function
//! takes a key `K` to look up, these take any borrowed form of it, so a `Map<String, V>` is asked
//! with a `&str`. A closure that cannot fail has the error [`Never`]: `ok(m.retain::<Never>(..))`.
// As in Blood, the tables are passed as lists.
// The translation keeps the shape of the source, as in `made`.
#![allow(clippy::style, clippy::complexity, clippy::perf, unused_parens)]
mod buf;
mod core;
mod hash;
mod ops;
mod table;
#[cfg(test)]
mod tests;
mod writes;

pub use self::core::*;
use crate::*;
pub use buf::*;
pub use hash::*;
use ops::*;
use std::borrow::Borrow;
pub use table::*;
use writes::*;

/// The error of a closure that cannot fail.
pub type Never = std::convert::Infallible;
/// The value of a call whose closure cannot fail.
#[inline(always)]
pub fn ok<T>(r: Result<T, Never>) -> T {
    let Ok(v) = r;
    v
}

/// Words of a byte view (`std.bytes`).
mod bytes {
    #[inline(always)]
    pub fn eq(a: &[u8], b: &[u8]) -> bool {
        a == b
    }
    #[inline(always)]
    pub fn load_u64_le(b: &[u8], at: u64) -> u64 {
        u64::from_le_bytes(b[at as usize..at as usize + 8].try_into().unwrap())
    }
    #[inline(always)]
    pub fn load_u32_le(b: &[u8], at: u64) -> u32 {
        u32::from_le_bytes(b[at as usize..at as usize + 4].try_into().unwrap())
    }
    #[inline(always)]
    pub fn store_u64_le_slice(b: &mut [u8], at: u64, v: u64) {
        b[at as usize..at as usize + 8].copy_from_slice(&v.to_le_bytes());
    }
}
