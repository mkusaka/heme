//! Blood's `std/cli`, translated by `blood2rs`.
// blood2rs writes this code. Lints about style would only ask for another spelling. The ones that find mistakes stay on.
#![allow(clippy::style, clippy::complexity, clippy::perf)]
#![allow(
    unused_imports,
    unused_parens,
    unused_braces,
    unused_variables,
    unused_assignments
)]
// Blood keeps fields and functions that nothing reads.
#![allow(dead_code)]
// Blood's tests end a branch that must not come with `assert false`.
#![cfg_attr(test, allow(clippy::assertions_on_constants))]
// Arms that Blood writes out though they say the same.
#![allow(clippy::if_same_then_else)]
// `while true`, and `match` where Rust has a function.
#![allow(while_true, clippy::manual_unwrap_or_default)]
pub use heme_rt as rt;

#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, ByteSet, Bytes, ColorMode, Decoded, DenseId, I8x16, I8x32, I16x8,
    I16x16, I32x8, IoError, M8x16, M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Map,
    NotFound, Os, OsPath, Overflow, Pair, Scoped, Set, Str, Tape, TestResult, U8x16, U8x32, U8x64,
    U16x16, U32x4, U32x8, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into,
    copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le,
    load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le,
    store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare,
};
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Bad, Errno, Exit, IoKind, Nonzero, Output, TempDir};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "complete.rs"]
mod complete;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli.rs"]
mod tests_cli;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli_f32.rs"]
mod tests_cli_f32;
#[allow(unused_imports)]
pub use complete::*;
#[path = "complete/bash.rs"]
mod complete_bash;
#[allow(unused_imports)]
pub use complete_bash::*;
#[path = "complete/fish.rs"]
mod complete_fish;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bash.rs"]
mod tests_bash;
#[allow(unused_imports)]
pub use complete_fish::*;
#[path = "complete/zsh.rs"]
mod complete_zsh;
#[allow(unused_imports)]
pub use complete_zsh::*;
#[path = "error.rs"]
mod error;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/complete.rs"]
mod tests_complete;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/derive.rs"]
mod tests_derive;
#[allow(unused_imports)]
pub use error::*;
#[path = "help.rs"]
mod help;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/error.rs"]
mod tests_error;
#[allow(unused_imports)]
pub use help::*;
#[path = "hits.rs"]
mod hits;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_hits.rs"]
mod tests_expanded_hits;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fish.rs"]
mod tests_fish;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/help.rs"]
mod tests_help;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/hits.rs"]
mod tests_hits;
#[allow(unused_imports)]
pub use hits::*;
#[path = "internal/helpers.rs"]
mod internal_helpers;
#[allow(unused_imports)]
pub use internal_helpers::*;
#[path = "internal/matches.rs"]
mod internal_matches;
#[allow(unused_imports)]
pub use internal_matches::*;
#[path = "interface.rs"]
mod lib;
#[allow(unused_imports)]
pub use lib::*;
#[path = "matches.rs"]
mod matches;
#[allow(unused_imports)]
pub use matches::*;
#[path = "parse.rs"]
mod parse;
#[allow(unused_imports)]
pub use parse::*;
#[path = "scan.rs"]
mod scan;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/parse.rs"]
mod tests_parse;
#[allow(unused_imports)]
pub use scan::*;
#[path = "spec.rs"]
mod spec;
#[allow(unused_imports)]
pub use spec::*;
#[path = "testing/contract.rs"]
mod testing_contract;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/spec.rs"]
mod tests_spec;
#[allow(unused_imports)]
pub use testing_contract::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_cli.rs"]
mod tests_expanded_cli;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_complete.rs"]
mod tests_expanded_complete;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_derive.rs"]
mod tests_expanded_derive;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_error.rs"]
mod tests_expanded_error;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_parse.rs"]
mod tests_expanded_parse;
