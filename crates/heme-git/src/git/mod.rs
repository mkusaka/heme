#[allow(unused_imports)]
use crate::rt;
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::TempDir;
#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, Bytes, DenseId, FileKind, I8x16, I8x32, I16x8, I16x16, I32x8, IoError,
    IoKind, M8x16, M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, NotFound, Os, Overflow,
    PathFlavor, Scoped, Sha1, Sha256, Stat, Str, Tape, TestResult, U8x16, U8x32, U8x64, U16x16,
    U32x4, U32x8, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within,
    heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be,
    load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be,
    store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "config/lex.rs"]
mod config_lex;
#[allow(unused_imports)]
pub use config_lex::*;
#[path = "oid.rs"]
mod oid;
#[allow(unused_imports)]
pub use oid::*;
#[path = "repo.rs"]
mod repo;
#[allow(unused_imports)]
pub use repo::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/lex.rs"]
mod tests_lex;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/repo.rs"]
mod tests_repo;
