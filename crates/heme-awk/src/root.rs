//! Blood's `bawk`, translated by `blood2rs`.
// blood2rs writes this code. Lints about style would only ask for another spelling. The ones that find mistakes stay on.
#![allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default
)]
// Blood's source says these: a count compared with its largest value, `(a * b) / (a * b)` to make a NaN, and 3.1415926 as input
// of a test.
#![allow(
    clippy::absurd_extreme_comparisons,
    clippy::eq_op,
    clippy::approx_constant
)]
// These would be mistakes of the translation.
#![deny(
    unconditional_recursion,
    unreachable_code,
    unused_must_use,
    overflowing_literals,
    arithmetic_overflow
)]
// Blood wants a first value for every variable, also where each way gives it another one before it is read.
#![allow(unused_assignments)]
#![allow(unused_imports, unused_parens, unused_braces, unused_variables)]
// Blood keeps fields that nothing reads, and lets public functions name types of the package.
#![allow(dead_code, private_interfaces, private_bounds)]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

include!("mods.rs");
