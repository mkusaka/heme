#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{CopyOptions, DirEntry, DirListing, FileTime, FlockMode, NativeFileFd, NativeWatchToken, ReadMap, SharedReadMap, Stat, SyncMode};
#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, ByteSet, Bytes, DenseId, Errno, Exit, Fd, FileKind, I16x16, I16x8, I32x8, I8x16, I8x32, IoError, IoKind, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Map, NotFound, OpenHow, Os, OsPath, Overflow, PipeChild, RawCommand, ReadPipeChild, Scoped, SigpipeGuard, SipKey, SpareWriter, SpawnOptions, StdinMode, Str, Stream, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "array.rs"]
mod array;
#[allow(unused_imports)]
pub use array::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/array.rs"]
mod tests_array;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/compound_assign.rs"]
mod tests_compound_assign;
#[path = "defs.rs"]
mod defs;
#[allow(unused_imports)]
pub use defs::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/eval_parity.rs"]
mod tests_eval_parity;
#[path = "fmt.rs"]
mod fmt;
#[allow(unused_imports)]
pub use fmt::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fmt.rs"]
mod tests_fmt;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/inline_budget.rs"]
mod tests_inline_budget;
#[path = "ir.rs"]
mod ir;
#[allow(unused_imports)]
pub use ir::*;
#[path = "main.rs"]
mod main;
#[allow(unused_imports)]
pub use main::*;
#[path = "num.rs"]
mod num;
#[allow(unused_imports)]
pub use num::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/num.rs"]
mod tests_num;
#[path = "opt.rs"]
mod opt;
#[allow(unused_imports)]
pub use opt::*;
#[path = "opt/callgraph.rs"]
mod opt_callgraph;
#[allow(unused_imports)]
pub use opt_callgraph::*;
#[path = "opt/emit.rs"]
mod opt_emit;
#[allow(unused_imports)]
pub use opt_emit::*;
#[path = "opt/fold.rs"]
mod opt_fold;
#[allow(unused_imports)]
pub use opt_fold::*;
#[path = "opt/inline.rs"]
mod opt_inline;
#[allow(unused_imports)]
pub use opt_inline::*;
#[path = "opt/licm.rs"]
mod opt_licm;
#[allow(unused_imports)]
pub use opt_licm::*;
#[path = "opt/lower.rs"]
mod opt_lower;
#[allow(unused_imports)]
pub use opt_lower::*;
#[path = "opt/num_loop.rs"]
mod opt_num_loop;
#[allow(unused_imports)]
pub use opt_num_loop::*;
#[path = "opt/ownership.rs"]
mod opt_ownership;
#[allow(unused_imports)]
pub use opt_ownership::*;
#[path = "opt/prefilter.rs"]
mod opt_prefilter;
#[allow(unused_imports)]
pub use opt_prefilter::*;
#[path = "opt/types_demand.rs"]
mod opt_types_demand;
#[allow(unused_imports)]
pub use opt_types_demand::*;
#[path = "opt/unbox.rs"]
mod opt_unbox;
#[allow(unused_imports)]
pub use opt_unbox::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/opt.rs"]
mod tests_opt;
#[path = "parser.rs"]
mod parser;
#[allow(unused_imports)]
pub use parser::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/parser.rs"]
mod tests_parser;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/pinv.rs"]
mod tests_pinv;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/prefilter_arr_len.rs"]
mod tests_prefilter_arr_len;
#[path = "record.rs"]
mod record;
#[allow(unused_imports)]
pub use record::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/record.rs"]
mod tests_record;
#[path = "regex_ere.rs"]
mod regex_ere;
#[allow(unused_imports)]
pub use regex_ere::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_ere.rs"]
mod tests_regex_ere;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/spine.rs"]
mod tests_spine;
#[path = "streams.rs"]
mod streams;
#[allow(unused_imports)]
pub use streams::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/streams.rs"]
mod tests_streams;
#[path = "syntax.rs"]
mod syntax;
#[allow(unused_imports)]
pub use syntax::*;
#[path = "utf.rs"]
mod utf;
#[allow(unused_imports)]
pub use utf::*;
#[path = "value.rs"]
mod value;
#[allow(unused_imports)]
pub use value::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/value_parity.rs"]
mod tests_value_parity;
#[path = "vm.rs"]
mod vm;
#[allow(unused_imports)]
pub use vm::*;
#[path = "vm/arrays.rs"]
mod vm_arrays;
#[allow(unused_imports)]
pub use vm_arrays::*;
#[path = "vm/builtins.rs"]
mod vm_builtins;
#[allow(unused_imports)]
pub use vm_builtins::*;
#[path = "vm/eval.rs"]
mod vm_eval;
#[allow(unused_imports)]
pub use vm_eval::*;
#[path = "vm/exec.rs"]
mod vm_exec;
#[allow(unused_imports)]
pub use vm_exec::*;
#[path = "vm/fast_paths.rs"]
mod vm_fast_paths;
#[allow(unused_imports)]
pub use vm_fast_paths::*;
#[path = "vm/format.rs"]
mod vm_format;
#[allow(unused_imports)]
pub use vm_format::*;
#[path = "vm/helpers.rs"]
mod vm_helpers;
#[allow(unused_imports)]
pub use vm_helpers::*;
#[path = "vm/io.rs"]
mod vm_io;
#[allow(unused_imports)]
pub use vm_io::*;
#[path = "vm/mem.rs"]
mod vm_mem;
#[allow(unused_imports)]
pub use vm_mem::*;
#[path = "vm/record.rs"]
mod vm_record;
#[allow(unused_imports)]
pub use vm_record::*;
#[path = "vm/stream.rs"]
mod vm_stream;
#[allow(unused_imports)]
pub use vm_stream::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/vm.rs"]
mod tests_vm;
#[path = "expanded/defs.rs"]
mod expanded_defs;
#[allow(unused_imports)]
pub use expanded_defs::*;
#[path = "expanded/ir.rs"]
mod expanded_ir;
#[allow(unused_imports)]
pub use expanded_ir::*;
#[path = "expanded/syntax.rs"]
mod expanded_syntax;
#[allow(unused_imports)]
pub use expanded_syntax::*;
#[path = "expanded/vm.rs"]
mod expanded_vm;
#[allow(unused_imports)]
pub use expanded_vm::*;
