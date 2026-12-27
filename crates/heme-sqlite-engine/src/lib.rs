//! Rust port of Blood's `bsqlite` engine.
//!
//! Blood keeps the engine in one flat namespace, so every module imports the
//! crate root and the root re-exports every module.

#![allow(
    ambiguous_glob_reexports,
    clippy::blocks_in_conditions,
    clippy::collapsible_match,
    clippy::doc_lazy_continuation,
    clippy::explicit_counter_loop,
    clippy::if_same_then_else,
    clippy::implicit_saturating_sub,
    clippy::large_enum_variant,
    clippy::len_without_is_empty,
    clippy::len_zero,
    clippy::manual_checked_ops,
    clippy::manual_clamp,
    clippy::manual_clear,
    clippy::manual_div_ceil,
    clippy::manual_filter,
    clippy::manual_find,
    clippy::manual_ignore_case_cmp,
    clippy::manual_is_ascii_check,
    clippy::manual_is_multiple_of,
    clippy::manual_map,
    clippy::manual_ok_err,
    clippy::manual_range_contains,
    clippy::manual_swap,
    clippy::manual_unwrap_or,
    clippy::manual_unwrap_or_default,
    clippy::match_result_ok,
    clippy::module_inception,
    clippy::needless_bool,
    clippy::needless_match,
    clippy::needless_late_init,
    clippy::ptr_arg,
    clippy::question_mark,
    clippy::redundant_closure,
    clippy::redundant_closure_call,
    clippy::same_item_push,
    clippy::single_match,
    clippy::sliced_string_as_bytes,
    clippy::slow_vector_initialization,
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::unnecessary_lazy_evaluations,
    clippy::unnecessary_to_owned,
    clippy::while_let_loop,
    reason = "the port keeps Blood's names, signatures, arithmetic and control flow"
)]

// Offsets and lengths are `u64` and become `usize` only to index memory.
#[cfg(not(target_pointer_width = "64"))]
compile_error!("heme-sqlite-engine needs a 64-bit target");

pub mod rt;

pub mod database;
pub mod error;
pub mod fts5;
pub mod functions;
pub mod memory;
pub mod output;
pub mod query;
pub mod real;
pub mod schema;
pub mod session;
pub mod sql;
pub mod storage;
pub mod tree;
pub mod value;
pub mod write;

pub use std::cmp::Ordering;

pub use database::*;
pub use error::*;
pub use fts5::*;
pub use functions::*;
pub use memory::*;
pub use output::*;
pub use query::*;
pub use real::*;
pub use schema::*;
pub use session::*;
pub use sql::*;
pub use storage::*;
pub use tree::*;
pub use value::*;
pub use write::*;

/// Text that Blood's `str` would keep inside the struct when it is short.
pub use compact_str::CompactString;
pub use rt::bytes::*;
pub use rt::eq::*;
pub use rt::fs::{self, *};
pub use rt::num::*;
pub use rt::path::PathFlavor;
pub use rt::rand::*;
pub use rt::scope::Scoped;
pub use rt::secure_map::{SecureMap, SipHash, SipKey};
pub use rt::shm::*;
pub use rt::simd::*;
pub use rt::sort::{sort_i64, sort_u64, sort_unstable_u64};
pub use rt::text::*;
pub use rt::time::*;
pub use rt::utf8::is_valid_utf8;
pub use rt::{
    Bytes, DenseId, FNV_BASIS, FNV_PRIME, Malformed, NotFound, Os, Overflow, ParseError, now_ns,
    target_os,
};
pub use std::ops::ControlFlow;
pub use std::sync::Arc;
pub use std::sync::atomic::AtomicU64;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&error_text(*self))
    }
}
impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
