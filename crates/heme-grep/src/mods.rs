#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Bad, CopyOptions, EnvCase, EnvEntryBytes, EnvMap, FlockMode, HelpLevel, MemFs, NativeFileFd, Nonzero, OpenHow, Output, Rng, SharedReadMap, Stat, SyncMode, TempDir, TempFile, Value};
#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, ArgOptions, ArgRole, Atomic, Attrs, Base64, BorrowedFd, Bytes, BytesOutput, CStat, CancelToken, Channel, CmdId, ColorMode, Command, DenseId, DirEntry, DirFd, Durability, Errno, Exit, Fd, FileId, FileKind, Header, I16x16, I16x8, I32x8, I8x16, I8x32, IoError, IoKind, Kind, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Matches, Mutex, NotFound, Os, OsPath, Overflow, Pair, PathFlavor, PipePair, ReadMap, Scoped, SendError, SigpipeGuard, SpawnActions, SpawnAttrs, SpawnPid, SpawnStatus, Spec, StatLayout, Str, Stream, Tape, TestResult, Timespec, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, Usage, UsageKind, Utf8Error, WinPrefix, WinPrefixKind, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "alt.rs"]
mod alt;
#[allow(unused_imports)]
pub use alt::*;
#[path = "alt/plan.rs"]
mod alt_plan;
#[allow(unused_imports)]
pub use alt_plan::*;
#[path = "alt/scan.rs"]
mod alt_scan;
#[allow(unused_imports)]
pub use alt_scan::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/alt_perf.rs"]
mod tests_alt_perf;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/binary.rs"]
mod tests_binary;
#[path = "cli.rs"]
mod cli;
#[allow(unused_imports)]
pub use cli::*;
#[path = "cli/parse.rs"]
mod cli_parse;
#[allow(unused_imports)]
pub use cli_parse::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli_path_fidelity.rs"]
mod tests_cli_path_fidelity;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/compression.rs"]
mod tests_compression;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/count_simd.rs"]
mod tests_count_simd;
#[path = "engine.rs"]
mod engine;
#[allow(unused_imports)]
pub use engine::*;
#[path = "file.rs"]
mod file;
#[allow(unused_imports)]
pub use file::*;
#[path = "file/decompress.rs"]
mod file_decompress;
#[allow(unused_imports)]
pub use file_decompress::*;
#[path = "file/huge.rs"]
mod file_huge;
#[allow(unused_imports)]
pub use file_huge::*;
#[path = "file/pread_par.rs"]
mod file_pread_par;
#[allow(unused_imports)]
pub use file_pread_par::*;
#[path = "file/read.rs"]
mod file_read;
#[allow(unused_imports)]
pub use file_read::*;
#[path = "file/stream.rs"]
mod file_stream;
#[allow(unused_imports)]
pub use file_stream::*;
#[path = "file/zip.rs"]
mod file_zip;
#[allow(unused_imports)]
pub use file_zip::*;
#[path = "fragments.rs"]
mod fragments;
#[allow(unused_imports)]
pub use fragments::*;
#[path = "fragments/write.rs"]
mod fragments_write;
#[allow(unused_imports)]
pub use fragments_write::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fragments.rs"]
mod tests_fragments;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/glob_not.rs"]
mod tests_glob_not;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/l1_bgrep_fast.rs"]
mod tests_l1_bgrep_fast;
#[path = "main.rs"]
mod main;
#[allow(unused_imports)]
pub use main::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/matching.rs"]
mod tests_matching;
#[path = "output.rs"]
mod output;
#[allow(unused_imports)]
pub use output::*;
#[path = "output/body.rs"]
mod output_body;
#[allow(unused_imports)]
pub use output_body::*;
#[path = "output/context.rs"]
mod output_context;
#[allow(unused_imports)]
pub use output_context::*;
#[path = "output/multiline.rs"]
mod output_multiline;
#[allow(unused_imports)]
pub use output_multiline::*;
#[path = "output/render.rs"]
mod output_render;
#[allow(unused_imports)]
pub use output_render::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/output.rs"]
mod tests_output;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/parallel.rs"]
mod tests_parallel;
#[path = "pattern.rs"]
mod pattern;
#[allow(unused_imports)]
pub use pattern::*;
#[path = "prefilter.rs"]
mod prefilter;
#[allow(unused_imports)]
pub use prefilter::*;
#[path = "prefilter/classes.rs"]
mod prefilter_classes;
#[allow(unused_imports)]
pub use prefilter_classes::*;
#[path = "prefilter/count.rs"]
mod prefilter_count;
#[allow(unused_imports)]
pub use prefilter_count::*;
#[path = "prefilter/fold.rs"]
mod prefilter_fold;
#[allow(unused_imports)]
pub use prefilter_fold::*;
#[path = "prefilter/fold/pairs.rs"]
mod prefilter_fold_pairs;
#[allow(unused_imports)]
pub use prefilter_fold_pairs::*;
#[path = "prefilter/fold/unicode.rs"]
mod prefilter_fold_unicode;
#[allow(unused_imports)]
pub use prefilter_fold_unicode::*;
#[path = "prefilter/uni_fold.rs"]
mod prefilter_uni_fold;
#[allow(unused_imports)]
pub use prefilter_uni_fold::*;
#[path = "search.rs"]
mod search;
#[allow(unused_imports)]
pub use search::*;
#[path = "search/human.rs"]
mod search_human;
#[allow(unused_imports)]
pub use search_human::*;
#[path = "search/literal.rs"]
mod search_literal;
#[allow(unused_imports)]
pub use search_literal::*;
#[path = "search/multiline.rs"]
mod search_multiline;
#[allow(unused_imports)]
pub use search_multiline::*;
#[path = "search/regex.rs"]
mod search_regex;
#[allow(unused_imports)]
pub use search_regex::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/test_helpers.rs"]
mod tests_test_helpers;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/types.rs"]
mod tests_types;
#[path = "walk/explicit.rs"]
mod walk_explicit;
#[allow(unused_imports)]
pub use walk_explicit::*;
#[path = "walk/ignore.rs"]
mod walk_ignore;
#[allow(unused_imports)]
pub use walk_ignore::*;
#[path = "walk/par.rs"]
mod walk_par;
#[allow(unused_imports)]
pub use walk_par::*;
#[path = "walk/par_sched.rs"]
mod walk_par_sched;
#[allow(unused_imports)]
pub use walk_par_sched::*;
#[path = "walk/reorder_sink.rs"]
mod walk_reorder_sink;
#[allow(unused_imports)]
pub use walk_reorder_sink::*;
#[path = "walk/seq.rs"]
mod walk_seq;
#[allow(unused_imports)]
pub use walk_seq::*;
#[path = "walk/types.rs"]
mod walk_types;
#[allow(unused_imports)]
pub use walk_types::*;
#[path = "walk/unsorted.rs"]
mod walk_unsorted;
#[allow(unused_imports)]
pub use walk_unsorted::*;
#[path = "walk/workers.rs"]
mod walk_workers;
#[allow(unused_imports)]
pub use walk_workers::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/walk.rs"]
mod tests_walk;
#[path = "expanded/cli.rs"]
mod expanded_cli;
#[allow(unused_imports)]
pub use expanded_cli::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/expanded_parallel.rs"]
mod tests_expanded_parallel;
