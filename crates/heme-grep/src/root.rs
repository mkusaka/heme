//! Blood's `bgrep`, translated by `blood2rs`.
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
// Blood writes `while true`.
#![allow(while_true)]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

include!("mods.rs");

// The part of `pkg/verify` that the tests use, by hand.
#[cfg(test)]
#[path = "tests/verify.rs"]
mod verify;
#[cfg(test)]
pub(crate) use heme_rt::Piece;

/// `HGREP_name`, or else `BGREP_name`: what is set for bgrep works here, too.
pub(crate) fn own_var(name: &str) -> Option<rt::Str> {
    rt::sys::env::var(&rt::text(&[&"HGREP_", &name]))
        .or_else(|| rt::sys::env::var(&rt::text(&[&"BGREP_", &name])))
}
#[cfg(test)]
mod own_tests;
