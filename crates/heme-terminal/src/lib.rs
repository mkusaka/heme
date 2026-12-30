//! Blood's `pkg/terminal`, translated by `blood2rs`.
// blood2rs writes this code. Lints about style would only ask for another spelling. The ones that find mistakes stay on.
#![allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default
)]
// These would be mistakes of the translation.
#![deny(
    unconditional_recursion,
    unused_must_use,
    overflowing_literals,
    arithmetic_overflow
)]
#![cfg_attr(not(test), deny(unreachable_code))]
// Blood wants a first value for every variable, also where each way gives it another one before it is read.
#![allow(unused_assignments)]
#![allow(unused_imports, unused_parens, unused_braces, unused_variables)]
// Blood keeps fields that nothing reads, and lets public functions name types of the package.
#![allow(dead_code, private_interfaces, private_bounds)]
// Two tests of Blood give a value behind `_exit`, so that both ways have one.
#![cfg_attr(test, allow(unreachable_code))]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

pub use rt::ColorDepth;

include!("mods.rs");
