#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Rng};
#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, Bytes, Case, Cluster, DenseId, I16x16, I16x8, I32x8, I8x16, I8x32, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Map, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "autolink.rs"]
mod autolink;
#[allow(unused_imports)]
pub use autolink::*;
#[path = "block.rs"]
mod block;
#[allow(unused_imports)]
pub use block::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/block.rs"]
mod tests_block;
#[path = "entity.rs"]
mod entity;
#[allow(unused_imports)]
pub use entity::*;
#[path = "flank.rs"]
mod flank;
#[allow(unused_imports)]
pub use flank::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/gfm.rs"]
mod tests_gfm;
#[path = "inline.rs"]
mod inline;
#[allow(unused_imports)]
pub use inline::*;
#[path = "inline/delims_links.rs"]
mod inline_delims_links;
#[allow(unused_imports)]
pub use inline_delims_links::*;
#[path = "inline/emit.rs"]
mod inline_emit;
#[allow(unused_imports)]
pub use inline_emit::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/inline.rs"]
mod tests_inline;
#[path = "md.rs"]
mod md;
#[allow(unused_imports)]
pub use md::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/md.rs"]
mod tests_md;
#[path = "raw.rs"]
mod raw;
#[allow(unused_imports)]
pub use raw::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/raw.rs"]
mod tests_raw;
#[path = "reference.rs"]
mod reference;
#[allow(unused_imports)]
pub use reference::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/reference.rs"]
mod tests_reference;
#[path = "render_ansi.rs"]
mod render_ansi;
#[allow(unused_imports)]
pub use render_ansi::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/render_ansi.rs"]
mod tests_render_ansi;
#[path = "render_html.rs"]
mod render_html;
#[allow(unused_imports)]
pub use render_html::*;
#[path = "scan.rs"]
mod scan;
#[allow(unused_imports)]
pub use scan::*;
#[path = "stream.rs"]
mod stream;
#[allow(unused_imports)]
pub use stream::*;
