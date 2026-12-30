//! Blood's `pkg/fuzzy`, translated by `blood2rs`.
// blood2rs writes this code. Lints about style would only ask for another spelling. The ones that find mistakes stay on.
#![allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default
)]
#![allow(
    unused_imports,
    unused_parens,
    unused_braces,
    unused_variables,
    unused_assignments
)]
// Blood keeps fields and functions that nothing reads, and lets public functions name types of the package.
#![allow(dead_code, private_interfaces, private_bounds)]
// Names and `mut` as in Blood.
#![allow(non_snake_case, unused_mut)]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, Bytes, Decoded, DenseId, I8x16, I8x32, I16x8, I16x16, I32x8, M8x16,
    M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, NotFound, Os, Overflow, Scoped, Str,
    Tape, TestResult, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, buf_reserve, bytes_reserve,
    bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be,
    load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at,
    set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le,
    swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "fuzzy.rs"]
mod fuzzy;
#[allow(unused_imports)]
pub use fuzzy::*;
#[path = "fuzzy_query.rs"]
mod fuzzy_query;
#[allow(unused_imports)]
pub use fuzzy_query::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy.rs"]
mod tests_fuzzy;
#[cfg(test)]
use rt::Rng;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy_anchor.rs"]
mod tests_fuzzy_anchor;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy_match.rs"]
mod tests_fuzzy_match;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy_query.rs"]
mod tests_fuzzy_query;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy_rank.rs"]
mod tests_fuzzy_rank;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fuzzy_score.rs"]
mod tests_fuzzy_score;
