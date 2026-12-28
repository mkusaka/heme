//! Blood's `btoml`, translated by `blood2rs`.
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
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, ArgOptions, ArgRole, Attrs, Bytes, CmdId, DenseId, Errno, Fd, FileId,
    FileKind, Header, I8x16, I8x32, I16x8, I16x16, I32x8, IoError, IoKind, Kind, M8x16, M8x32,
    M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Matches, NotFound, OpenHow, Os, OsPath,
    Overflow, PathFlavor, PushGrown, RawOperand, ReadMap, Scoped, Spec, Stat, Str, Tape,
    TestResult, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, Usage, UsageKind, buf_reserve,
    bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at,
    load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns,
    remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be,
    store_u64_le, swap_remove_at, target_os, write_spare,
};
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{
    BytesOutput, Command, CopyOptions, DirEntry, DirListing, Exit, FlockMode, NativeFileFd,
    Nonzero, Output, RawCommand, SharedReadMap, SyncMode, TempDir,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "main.rs"]
mod main;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/btoml.rs"]
mod tests_btoml;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli_path_fidelity.rs"]
mod tests_cli_path_fidelity;
#[allow(unused_imports)]
pub use main::*;
#[path = "expanded/main.rs"]
mod expanded_main;
#[allow(unused_imports)]
pub use expanded_main::*;
