//! Blood's `pkg/toml`, translated by `blood2rs`.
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
// A loop of `JsonCursor` always leaves in its first round, as in Blood.
#![allow(clippy::never_loop)]
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::Bad;
#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, ByteSet, Bytes, DenseId, I8x16, I8x32, I16x8, I16x16, I32x8, M8x16,
    M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Map, NotFound, Os, Overflow, PushGrown,
    Scoped, Set, SpareWriter, Str, Tape, TestResult, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8,
    buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs,
    insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le,
    mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le,
    store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "cst.rs"]
mod cst;
#[allow(unused_imports)]
pub use cst::*;
#[path = "edit.rs"]
mod edit;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cst_path.rs"]
mod tests_cst_path;
#[allow(unused_imports)]
pub use edit::*;
#[path = "edit/batch.rs"]
mod edit_batch;
#[allow(unused_imports)]
pub use edit_batch::*;
#[path = "edit/containers.rs"]
mod edit_containers;
#[allow(unused_imports)]
pub use edit_containers::*;
#[path = "edit/sections.rs"]
mod edit_sections;
#[allow(unused_imports)]
pub use edit_sections::*;
#[path = "fmt.rs"]
mod fmt;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/edit_fmt.rs"]
mod tests_edit_fmt;
#[allow(unused_imports)]
pub use fmt::*;
#[path = "json.rs"]
mod json;
#[allow(unused_imports)]
pub use json::*;
#[path = "parse/core.rs"]
mod parse_core;
#[allow(unused_imports)]
pub use parse_core::*;
#[path = "parse/core/document.rs"]
mod parse_core_document;
#[allow(unused_imports)]
pub use parse_core_document::*;
#[path = "parse/core/flat.rs"]
mod parse_core_flat;
#[allow(unused_imports)]
pub use parse_core_flat::*;
#[path = "parse/doc.rs"]
mod parse_doc;
#[allow(unused_imports)]
pub use parse_doc::*;
#[path = "parse/doc/tree.rs"]
mod parse_doc_tree;
#[allow(unused_imports)]
pub use parse_doc_tree::*;
#[path = "parse/string.rs"]
mod parse_string;
#[allow(unused_imports)]
pub use parse_string::*;
#[path = "parse/value.rs"]
mod parse_value;
#[allow(unused_imports)]
pub use parse_value::*;
#[path = "parse/value/fast.rs"]
mod parse_value_fast;
#[allow(unused_imports)]
pub use parse_value_fast::*;
#[path = "parse/value/scalar.rs"]
mod parse_value_scalar;
#[allow(unused_imports)]
pub use parse_value_scalar::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/rules.rs"]
mod tests_rules;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/toml.rs"]
mod tests_toml;
#[path = "value.rs"]
mod value;
#[allow(unused_imports)]
pub use value::*;
