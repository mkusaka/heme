#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, BinaryHeap, Bytes, DenseId, I16x16, I16x8, I32x8, I8x16, I8x32, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, NotFound, Os, Overflow, Reader, Reverse, Scoped, Set, Str, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, VarintStatus, Writer, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/binfmt_audit.rs"]
mod tests_binfmt_audit;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/binfmt.rs"]
mod tests_binfmt;
#[path = "codesign.rs"]
mod codesign;
#[allow(unused_imports)]
pub use codesign::*;
#[path = "dwarf_line.rs"]
mod dwarf_line;
#[allow(unused_imports)]
pub use dwarf_line::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/dwarf_line.rs"]
mod tests_dwarf_line;
#[path = "elf64.rs"]
mod elf64;
#[allow(unused_imports)]
pub use elf64::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/elf64.rs"]
mod tests_elf64;
#[path = "endian.rs"]
mod endian;
#[allow(unused_imports)]
pub use endian::*;
#[path = "macho64.rs"]
mod macho64;
#[allow(unused_imports)]
pub use macho64::*;
#[path = "patch.rs"]
mod patch;
#[allow(unused_imports)]
pub use patch::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/patch_miss.rs"]
mod tests_patch_miss;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/patch.rs"]
mod tests_patch;
#[path = "pe.rs"]
mod pe;
#[allow(unused_imports)]
pub use pe::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/pe_rva.rs"]
mod tests_pe_rva;
#[path = "x86_isa_scan.rs"]
mod x86_isa_scan;
#[allow(unused_imports)]
pub use x86_isa_scan::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/x86_isa_scan.rs"]
mod tests_x86_isa_scan;
