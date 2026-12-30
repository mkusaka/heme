//! Blood's `bdiff`, translated by `blood2rs`.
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
    AllocBudget, AnyError, ArgOptions, ArgRole, Attrs, BorrowedFd, Bytes, CmdId, ColorMode,
    DenseId, DirFd, Errno, Fd, FileKind, Header, I8x16, I8x32, I16x8, I16x16, I32x8, IoError,
    IoKind, M8x16, M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Matches, NotFound, Os,
    OsPath, Overflow, ParseError, PathFlavor, Scoped, SpareWriter, Spec, Stat, Str, Tape,
    TestResult, Timestamp, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, Usage, UsageKind, Weekday,
    buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs,
    insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le,
    mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le,
    store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare,
};
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{
    Command, CopyOptions, DirEntry, DirListing, Exit, FileTime, FlockMode, NativeFileFd,
    NativeWatchToken, Output, PipePair, ReadMap, SharedReadMap, SyncMode, TempDir,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "brief.rs"]
mod brief;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bdiff.rs"]
mod tests_bdiff;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/side.rs"]
mod tests_side;
#[allow(unused_imports)]
pub use brief::*;
use rt::OpenHow;
#[path = "directory.rs"]
mod directory;
#[allow(unused_imports)]
pub use directory::*;
#[path = "file.rs"]
mod file;
#[allow(unused_imports)]
pub use file::*;
#[path = "format.rs"]
mod format;
#[allow(unused_imports)]
pub use format::*;
#[path = "main.rs"]
mod main;
#[allow(unused_imports)]
pub use main::*;
#[path = "options.rs"]
mod options;
#[allow(unused_imports)]
pub use options::*;
#[path = "patch.rs"]
mod patch;
#[allow(unused_imports)]
pub use patch::*;
#[path = "read.rs"]
mod read;
#[allow(unused_imports)]
pub use read::*;
#[path = "side.rs"]
mod side;
#[allow(unused_imports)]
pub use side::*;
#[path = "title.rs"]
mod title;
#[allow(unused_imports)]
pub use title::*;
#[path = "expanded/options.rs"]
mod expanded_options;
#[allow(unused_imports)]
pub use expanded_options::*;
