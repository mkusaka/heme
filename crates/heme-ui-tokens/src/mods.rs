#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, Bytes, Decoded, DenseId, I16x16, I16x8, I32x8, I8x16, I8x32, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Map, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, Value, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "area.rs"]
mod area;
#[allow(unused_imports)]
pub use area::*;
#[path = "bidi.rs"]
mod bidi;
#[allow(unused_imports)]
pub use bidi::*;
#[path = "cell_bits.rs"]
mod cell_bits;
#[allow(unused_imports)]
pub use cell_bits::*;
#[path = "dtcg.rs"]
mod dtcg;
#[allow(unused_imports)]
pub use dtcg::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/dtcg.rs"]
mod tests_dtcg;
#[path = "keys.rs"]
mod keys;
#[allow(unused_imports)]
pub use keys::*;
#[path = "measure.rs"]
mod measure;
#[allow(unused_imports)]
pub use measure::*;
#[path = "rich_text.rs"]
mod rich_text;
#[allow(unused_imports)]
pub use rich_text::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/rich_text.rs"]
mod tests_rich_text;
#[path = "spec.rs"]
mod spec;
#[allow(unused_imports)]
pub use spec::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/spec.rs"]
mod tests_spec;
#[path = "text.rs"]
mod text;
#[allow(unused_imports)]
pub use text::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/text.rs"]
mod tests_text;
#[path = "theme.rs"]
mod theme;
#[allow(unused_imports)]
pub use theme::*;
#[path = "theme_table.rs"]
mod theme_table;
#[allow(unused_imports)]
pub use theme_table::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/theme_table.rs"]
mod tests_theme_table;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/theme.rs"]
mod tests_theme;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/tokens.rs"]
mod tests_tokens;
#[path = "expanded/keys.rs"]
mod expanded_keys;
#[allow(unused_imports)]
pub use expanded_keys::*;
