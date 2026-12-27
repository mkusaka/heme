//! Integers as text (`std.text`, `std.bytes`).
pub use heme_rt::bytes_::{push_i64 as push_i64_text, push_u64 as push_u64_text};
pub use heme_rt::text::{decimal_len, write_decimal, write_i64};
