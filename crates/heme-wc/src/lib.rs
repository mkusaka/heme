//! Blood's `bwc`, translated by `blood2rs`.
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
pub use heme_rt as rt;

#[cfg(test)]
#[global_allocator]
static COUNTING: heme_rt::testing::Counting = heme_rt::testing::Counting;

#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, ArgOptions, ArgRole, Atomic, Attrs, ByteSet, Bytes, CStat, CmdId,
    DenseId, DirFd, Errno, Fd, FileKind, Header, I8x16, I8x32, I16x8, I16x16, I32x8, IoError,
    IoKind, M8x16, M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Matches, NotFound, Os,
    OsPath, Overflow, Scoped, Shell, Spec, Stat, Str, Tape, TestResult, U8x16, U8x32, U8x64,
    U16x16, U32x4, U32x8, Usage, UsageKind, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes,
    copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be,
    load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be,
    store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at,
    target_os, write_spare,
};
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{
    Command, Duration, Exit, MmapTable, MmapTableBuilder, OpenHow, Output, PipePair, ReadMap,
    SpawnStatus, TempDir,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "count.rs"]
mod count;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bwc.rs"]
mod tests_bwc;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/parallel.rs"]
mod tests_parallel;
#[allow(unused_imports)]
pub use count::*;
#[path = "count/max_line.rs"]
mod count_max_line;
#[allow(unused_imports)]
pub use count_max_line::*;
#[path = "count/width.rs"]
mod count_width;
#[allow(unused_imports)]
pub use count_width::*;
#[path = "count/words.rs"]
mod count_words;
#[allow(unused_imports)]
pub use count_words::*;
#[path = "main.rs"]
mod main;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/mmap_table_user.rs"]
mod tests_mmap_table_user;
#[allow(unused_imports)]
pub use main::*;
#[path = "expanded/main.rs"]
mod expanded_main;
#[allow(unused_imports)]
pub use expanded_main::*;
