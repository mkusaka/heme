#[allow(unused_imports)]
use crate::rt;
#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, Bytes, DenseId, I8x16, I8x32, I16x8, I16x16, I32x8, M8x16, M8x32, M8x64,
    M16x8, M16x16, M32x4, M32x8, Malformed, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult,
    U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, buf_reserve, bytes_reserve, bytes_to_str,
    copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le,
    load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at,
    store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le,
    swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "deflate/lib.rs"]
mod deflate_lib;
#[allow(unused_imports)]
pub use deflate_lib::*;
#[path = "deflate/encode/dispatch.rs"]
mod deflate_encode_dispatch;
#[allow(unused_imports)]
pub use deflate_encode_dispatch::*;
#[path = "deflate/encode/dp.rs"]
mod deflate_encode_dp;
#[allow(unused_imports)]
pub use deflate_encode_dp::*;
#[path = "deflate/encode/fast.rs"]
mod deflate_encode_fast;
#[allow(unused_imports)]
pub use deflate_encode_fast::*;
#[path = "deflate/encode/huff.rs"]
mod deflate_encode_huff;
#[allow(unused_imports)]
pub use deflate_encode_huff::*;
#[path = "deflate/encode/mid.rs"]
mod deflate_encode_mid;
#[allow(unused_imports)]
pub use deflate_encode_mid::*;
#[path = "deflate/encode/scratch.rs"]
mod deflate_encode_scratch;
#[allow(unused_imports)]
pub use deflate_encode_scratch::*;
#[path = "deflate/encode/tokens.rs"]
mod deflate_encode_tokens;
#[allow(unused_imports)]
pub use deflate_encode_tokens::*;
#[path = "deflate/inflate/compact.rs"]
mod deflate_inflate_compact;
#[allow(unused_imports)]
pub use deflate_inflate_compact::*;
#[path = "deflate/inflate/fast.rs"]
mod deflate_inflate_fast;
#[allow(unused_imports)]
pub use deflate_inflate_fast::*;
#[path = "deflate/inflate/prefix.rs"]
mod deflate_inflate_prefix;
#[allow(unused_imports)]
pub use deflate_inflate_prefix::*;
#[path = "deflate/inflate/tables.rs"]
mod deflate_inflate_tables;
#[allow(unused_imports)]
pub use deflate_inflate_tables::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/deflate.rs"]
mod tests_deflate;
