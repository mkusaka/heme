#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Rng};
#[allow(unused_imports)]
pub(crate) use rt::{AllocBudget, AnyError, ByteSet, ByteSetMode, Bytes, Decoded, DenseId, I16x16, I16x8, I32x8, I8x16, I8x32, M16x16, M16x8, M32x4, M32x8, M8x16, M8x32, M8x64, Malformed, Map, NotFound, Os, Overflow, Scoped, Str, Tape, TestResult, U16x16, U32x4, U32x8, U8x16, U8x32, U8x64, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into, copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "aho.rs"]
mod aho;
#[allow(unused_imports)]
pub use aho::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/aho.rs"]
mod tests_aho;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/aho_word_list.rs"]
mod tests_aho_word_list;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/bitstate.rs"]
mod tests_bitstate;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/compile_options.rs"]
mod tests_compile_options;
#[path = "engine/literal.rs"]
mod engine_literal;
#[allow(unused_imports)]
pub use engine_literal::*;
#[path = "engine/parse_tree.rs"]
mod engine_parse_tree;
#[allow(unused_imports)]
pub use engine_parse_tree::*;
#[path = "engine/run.rs"]
mod engine_run;
#[allow(unused_imports)]
pub use engine_run::*;
#[path = "fast_lit.rs"]
mod fast_lit;
#[allow(unused_imports)]
pub use fast_lit::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fast_lit.rs"]
mod tests_fast_lit;
#[path = "find/exact.rs"]
mod find_exact;
#[allow(unused_imports)]
pub use find_exact::*;
#[path = "find/forward.rs"]
mod find_forward;
#[allow(unused_imports)]
pub use find_forward::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/l2_regex_fast.rs"]
mod tests_l2_regex_fast;
#[path = "match.rs"]
mod match_;
#[allow(unused_imports)]
pub use match_::*;
#[path = "match/find.rs"]
mod match_find;
#[allow(unused_imports)]
pub use match_find::*;
#[path = "match/scan.rs"]
mod match_scan;
#[allow(unused_imports)]
pub use match_scan::*;
#[path = "match/scan/loops.rs"]
mod match_scan_loops;
#[allow(unused_imports)]
pub use match_scan_loops::*;
#[path = "parse.rs"]
mod parse;
#[allow(unused_imports)]
pub use parse::*;
#[path = "parse/analyze.rs"]
mod parse_analyze;
#[allow(unused_imports)]
pub use parse_analyze::*;
#[path = "parse/classes.rs"]
mod parse_classes;
#[allow(unused_imports)]
pub use parse_classes::*;
#[path = "parse/escapes.rs"]
mod parse_escapes;
#[allow(unused_imports)]
pub use parse_escapes::*;
#[path = "parse/posix.rs"]
mod parse_posix;
#[allow(unused_imports)]
pub use parse_posix::*;
#[path = "parse/sets.rs"]
mod parse_sets;
#[allow(unused_imports)]
pub use parse_sets::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/parse_bounds.rs"]
mod tests_parse_bounds;
#[path = "pattern.rs"]
mod pattern;
#[allow(unused_imports)]
pub use pattern::*;
#[path = "pcre.rs"]
mod pcre;
#[allow(unused_imports)]
pub use pcre::*;
#[path = "pcre/analyze.rs"]
mod pcre_analyze;
#[allow(unused_imports)]
pub use pcre_analyze::*;
#[path = "pcre/atoms.rs"]
mod pcre_atoms;
#[allow(unused_imports)]
pub use pcre_atoms::*;
#[path = "pcre/compile.rs"]
mod pcre_compile;
#[allow(unused_imports)]
pub use pcre_compile::*;
#[path = "pcre/parse.rs"]
mod pcre_parse;
#[allow(unused_imports)]
pub use pcre_parse::*;
#[path = "pcre/prefilter.rs"]
mod pcre_prefilter;
#[allow(unused_imports)]
pub use pcre_prefilter::*;
#[path = "pcre/prefilter/extract.rs"]
mod pcre_prefilter_extract;
#[allow(unused_imports)]
pub use pcre_prefilter_extract::*;
#[path = "pcre/scan.rs"]
mod pcre_scan;
#[allow(unused_imports)]
pub use pcre_scan::*;
#[path = "pcre/search.rs"]
mod pcre_search;
#[allow(unused_imports)]
pub use pcre_search::*;
#[path = "pcre/vm.rs"]
mod pcre_vm;
#[allow(unused_imports)]
pub use pcre_vm::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/pcre_parse.rs"]
mod tests_pcre_parse;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/pcre_prefilter.rs"]
mod tests_pcre_prefilter;
#[path = "pike.rs"]
mod pike;
#[allow(unused_imports)]
pub use pike::*;
#[path = "pike/bitstate.rs"]
mod pike_bitstate;
#[allow(unused_imports)]
pub use pike_bitstate::*;
#[path = "pike/compile.rs"]
mod pike_compile;
#[allow(unused_imports)]
pub use pike_compile::*;
#[path = "pike/search.rs"]
mod pike_search;
#[allow(unused_imports)]
pub use pike_search::*;
#[path = "pike/template.rs"]
mod pike_template;
#[allow(unused_imports)]
pub use pike_template::*;
#[path = "pike/vm.rs"]
mod pike_vm;
#[allow(unused_imports)]
pub use pike_vm::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/pike_perf.rs"]
mod tests_pike_perf;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/posix_dialect.rs"]
mod tests_posix_dialect;
#[path = "prefilter.rs"]
mod prefilter;
#[allow(unused_imports)]
pub use prefilter::*;
#[path = "prefilter/extract.rs"]
mod prefilter_extract;
#[allow(unused_imports)]
pub use prefilter_extract::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/re2_vectors.rs"]
mod tests_re2_vectors;
#[path = "regex.rs"]
mod regex;
#[allow(unused_imports)]
pub use regex::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_literal.rs"]
mod tests_regex_literal;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_offset_sink.rs"]
mod tests_regex_offset_sink;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_pcre.rs"]
mod tests_regex_pcre;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_pike.rs"]
mod tests_regex_pike;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_prefilter.rs"]
mod tests_regex_prefilter;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_run.rs"]
mod tests_regex_run;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex_teddy.rs"]
mod tests_regex_teddy;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/regex.rs"]
mod tests_regex;
#[path = "teddy.rs"]
mod teddy;
#[allow(unused_imports)]
pub use teddy::*;
#[path = "teddy/batch.rs"]
mod teddy_batch;
#[allow(unused_imports)]
pub use teddy_batch::*;
#[path = "teddy/build.rs"]
mod teddy_build;
#[allow(unused_imports)]
pub use teddy_build::*;
#[path = "teddy/extract.rs"]
mod teddy_extract;
#[allow(unused_imports)]
pub use teddy_extract::*;
#[path = "teddy/prefilter.rs"]
mod teddy_prefilter;
#[allow(unused_imports)]
pub use teddy_prefilter::*;
#[path = "teddy/scan.rs"]
mod teddy_scan;
#[allow(unused_imports)]
pub use teddy_scan::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/packed.rs"]
mod tests_packed;
#[path = "ucd/scripts.rs"]
mod ucd_scripts;
#[allow(unused_imports)]
pub use ucd_scripts::*;
#[path = "ucd/ucd.rs"]
mod ucd_ucd;
#[allow(unused_imports)]
pub use ucd_ucd::*;
#[path = "ucd/unicode16_props.rs"]
mod ucd_unicode16_props;
#[allow(unused_imports)]
pub use ucd_unicode16_props::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/ucd_scripts.rs"]
mod tests_ucd_scripts;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/unicode16_props.rs"]
mod tests_unicode16_props;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v014_parity.rs"]
mod tests_v014_parity;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v015_regex_parity.rs"]
mod tests_v015_regex_parity;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v016_bytes.rs"]
mod tests_v016_bytes;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v016_pcre_regex.rs"]
mod tests_v016_pcre_regex;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v017_issue250.rs"]
mod tests_v017_issue250;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/v018_regex_fix.rs"]
mod tests_v018_regex_fix;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/word_boundary.rs"]
mod tests_word_boundary;
