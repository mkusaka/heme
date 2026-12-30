//! Blood's `pkg/diff`, translated by `blood2rs`.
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
// Blood keeps fields that nothing reads, and lets public functions name types of the package.
#![allow(dead_code, private_interfaces, private_bounds)]
// Blood's tests end a branch that must not come with `assert false`.
#![cfg_attr(test, allow(clippy::assertions_on_constants))]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::Rng;
#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, Bytes, Decoded, DenseId, I8x16, I8x32, I16x8, I16x16, I32x8, M8x16,
    M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, NotFound, Os, Overflow, Scoped, Set,
    SpareWriter, Str, Tape, TestResult, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, buf_reserve,
    bytes_reserve, bytes_to_str, copy_into, copy_within, heap_allocs, insert_at, load_u16_be,
    load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at,
    set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le,
    swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "align.rs"]
mod align;
#[allow(unused_imports)]
pub use align::*;
#[path = "classes.rs"]
mod classes;
#[allow(unused_imports)]
pub use classes::*;
#[path = "compare.rs"]
mod compare;
#[allow(unused_imports)]
pub use compare::*;
#[path = "diff.rs"]
mod diff;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/compare.rs"]
mod tests_compare;
#[allow(unused_imports)]
pub use diff::*;
#[path = "differ.rs"]
mod differ;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/diff.rs"]
mod tests_diff;
#[allow(unused_imports)]
pub use differ::*;
#[path = "edit_match.rs"]
mod edit_match;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/differ.rs"]
mod tests_differ;
#[allow(unused_imports)]
pub use edit_match::*;
#[path = "edit_match/align.rs"]
mod edit_match_align;
#[allow(unused_imports)]
pub use edit_match_align::*;
#[path = "ffi.rs"]
mod ffi;
#[allow(unused_imports)]
pub use ffi::*;
#[path = "frontier.rs"]
mod frontier;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/ffi.rs"]
mod tests_ffi;
#[allow(unused_imports)]
pub use frontier::*;
#[path = "jsdiff.rs"]
mod jsdiff;
#[allow(unused_imports)]
pub use jsdiff::*;
#[path = "lines.rs"]
mod lines;
#[allow(unused_imports)]
pub use lines::*;
#[path = "merge3.rs"]
mod merge3;
#[allow(unused_imports)]
pub use merge3::*;
#[path = "patch.rs"]
mod patch;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/merge3.rs"]
mod tests_merge3;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/merge3_slide.rs"]
mod tests_merge3_slide;
#[allow(unused_imports)]
pub use patch::*;
#[path = "render.rs"]
mod render;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/patch.rs"]
mod tests_patch;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/patch_crlf.rs"]
mod tests_patch_crlf;
#[allow(unused_imports)]
pub use render::*;
#[path = "sparse.rs"]
mod sparse;
#[allow(unused_imports)]
pub use sparse::*;
