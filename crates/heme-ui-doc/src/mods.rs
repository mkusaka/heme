#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, Bytes, DenseId, I16x16, I16x8, I32x8, I8x16, I8x32, Key, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "contract.rs"]
mod contract;
#[allow(unused_imports)]
pub use contract::*;
#[path = "doc.rs"]
mod doc;
#[allow(unused_imports)]
pub use doc::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/doc.rs"]
mod tests_doc;
#[path = "limit.rs"]
mod limit;
#[allow(unused_imports)]
pub use limit::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/limit.rs"]
mod tests_limit;
