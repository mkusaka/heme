#[allow(unused_imports)]
use crate::rt;
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::IoError;
#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, Bytes, DenseId, I8x16, I8x32, I16x8, I16x16, I32x8, M8x16, M8x32, M8x64,
    M16x8, M16x16, M32x4, M32x8, Malformed, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult,
    U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, Xxh64, buf_reserve, bytes_reserve, bytes_to_str,
    copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le,
    load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at,
    store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le,
    swap_remove_at, target_os, write_spare,
};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "zstd/lib.rs"]
mod zstd_lib;
#[allow(unused_imports)]
pub use zstd_lib::*;
#[path = "zstd/decode.rs"]
mod zstd_decode;
#[allow(unused_imports)]
pub use zstd_decode::*;
#[path = "zstd/decode/fse.rs"]
mod zstd_decode_fse;
#[allow(unused_imports)]
pub use zstd_decode_fse::*;
#[path = "zstd/decode/huff.rs"]
mod zstd_decode_huff;
#[allow(unused_imports)]
pub use zstd_decode_huff::*;
#[path = "zstd/decode/literals.rs"]
mod zstd_decode_literals;
#[allow(unused_imports)]
pub use zstd_decode_literals::*;
#[path = "zstd/decode/seq_core.rs"]
mod zstd_decode_seq_core;
#[allow(unused_imports)]
pub use zstd_decode_seq_core::*;
#[path = "zstd/decode/seq_fast.rs"]
mod zstd_decode_seq_fast;
#[allow(unused_imports)]
pub use zstd_decode_seq_fast::*;
#[path = "zstd/decode/stream.rs"]
mod zstd_decode_stream;
#[allow(unused_imports)]
pub use zstd_decode_stream::*;
#[path = "zstd/encode.rs"]
mod zstd_encode;
#[allow(unused_imports)]
pub use zstd_encode::*;
#[path = "zstd/encode/fse.rs"]
mod zstd_encode_fse;
#[allow(unused_imports)]
pub use zstd_encode_fse::*;
#[path = "zstd/encode/huff.rs"]
mod zstd_encode_huff;
#[allow(unused_imports)]
pub use zstd_encode_huff::*;
#[path = "zstd/encode/match_find.rs"]
mod zstd_encode_match_find;
#[allow(unused_imports)]
pub use zstd_encode_match_find::*;
#[path = "zstd/encode/sequences.rs"]
mod zstd_encode_sequences;
#[allow(unused_imports)]
pub use zstd_encode_sequences::*;
#[path = "zstd/tables.rs"]
mod zstd_tables;
#[allow(unused_imports)]
pub use zstd_tables::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/zstd.rs"]
mod tests_zstd;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/zstd_decode_audit.rs"]
mod tests_zstd_decode_audit;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/zstd_dict.rs"]
mod tests_zstd_dict;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/zstd_options.rs"]
mod tests_zstd_options;
