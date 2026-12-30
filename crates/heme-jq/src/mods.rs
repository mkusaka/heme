#[allow(unused_imports)]
pub(crate) use rt::{
    AllocBudget, AnyError, ArgOptions, ArgRole, Attrs, Bad, Base64, Base64Mode, Bytes, CmdId, Date,
    DenseId, Fd, FeedResult, FileKind, Framer, FramerError, FramerOptions, I8x16, I8x32, I16x8,
    I16x16, I32x8, IoError, Kind, M8x16, M8x32, M8x64, M16x8, M16x16, M32x4, M32x8, Malformed, Map,
    Matches, NotFound, Number, OpenHow, Os, OsPath, Overflow, ParseError, PathFlavor, PercentSet,
    PushGrown, PutStrOptions, RawOperand, Scoped, Set, SpareWriter, Stat, Str, Surrogates, Tape,
    TestResult, Timestamp, U8x16, U8x32, U8x64, U16x16, U32x4, U32x8, Usage, UsageKind, Utf8Error,
    ValueSpan, WinPrefixKind, buf_reserve, bytes_reserve, bytes_to_str, copy_bytes, copy_into,
    copy_within, heap_allocs, insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le,
    load_u64_be, load_u64_le, mul_hi, now_ns, remove_at, set_at, store_u16_be, store_u16_le,
    store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, target_os, write_spare,
};
#[cfg(test)]
#[allow(unused_imports)]
pub(crate) use rt::{Exit, IoKind, TempDir};
#[allow(unused_imports)]
pub(crate) use std::cmp::Ordering;
#[path = "builtins.rs"]
mod builtins;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/add_fold.rs"]
mod tests_add_fold;
#[allow(unused_imports)]
pub use builtins::*;
#[path = "builtins/dates.rs"]
mod builtins_dates;
#[allow(unused_imports)]
pub use builtins_dates::*;
#[path = "builtins/elementary.rs"]
mod builtins_elementary;
#[allow(unused_imports)]
pub use builtins_elementary::*;
#[path = "builtins/events.rs"]
mod builtins_events;
#[allow(unused_imports)]
pub use builtins_events::*;
#[path = "builtins/formats.rs"]
mod builtins_formats;
#[allow(unused_imports)]
pub use builtins_formats::*;
#[path = "builtins/regex.rs"]
mod builtins_regex;
#[allow(unused_imports)]
pub use builtins_regex::*;
#[path = "builtins/shapes.rs"]
mod builtins_shapes;
#[allow(unused_imports)]
pub use builtins_shapes::*;
#[path = "builtins/special.rs"]
mod builtins_special;
#[allow(unused_imports)]
pub use builtins_special::*;
#[path = "builtins/with_arg.rs"]
mod builtins_with_arg;
#[allow(unused_imports)]
pub use builtins_with_arg::*;
#[path = "builtins/zone.rs"]
mod builtins_zone;
#[allow(unused_imports)]
pub use builtins_zone::*;
#[path = "eval.rs"]
mod eval;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/builtins.rs"]
mod tests_builtins;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli.rs"]
mod tests_cli;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/cli_path_fidelity.rs"]
mod tests_cli_path_fidelity;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/engine.rs"]
mod tests_engine;
#[allow(unused_imports)]
pub use eval::*;
#[path = "eval/binary.rs"]
mod eval_binary;
#[allow(unused_imports)]
pub use eval_binary::*;
#[path = "eval/calls.rs"]
mod eval_calls;
#[allow(unused_imports)]
pub use eval_calls::*;
#[path = "eval/count.rs"]
mod eval_count;
#[allow(unused_imports)]
pub use eval_count::*;
#[path = "eval/limited.rs"]
mod eval_limited;
#[allow(unused_imports)]
pub use eval_limited::*;
#[path = "eval/owned.rs"]
mod eval_owned;
#[allow(unused_imports)]
pub use eval_owned::*;
#[path = "eval/patterns.rs"]
mod eval_patterns;
#[allow(unused_imports)]
pub use eval_patterns::*;
#[path = "eval/read_origin.rs"]
mod eval_read_origin;
#[allow(unused_imports)]
pub use eval_read_origin::*;
#[path = "eval/stage.rs"]
mod eval_stage;
#[allow(unused_imports)]
pub use eval_stage::*;
#[path = "eval/streams.rs"]
mod eval_streams;
#[allow(unused_imports)]
pub use eval_streams::*;
#[path = "fast/doc.rs"]
mod fast_doc;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/execution.rs"]
mod tests_execution;
#[allow(unused_imports)]
pub use fast_doc::*;
#[path = "fast/match.rs"]
mod fast_match;
#[allow(unused_imports)]
pub use fast_match::*;
#[path = "fast/scan.rs"]
mod fast_scan;
#[allow(unused_imports)]
pub use fast_scan::*;
#[path = "fast/stream.rs"]
mod fast_stream;
#[allow(unused_imports)]
pub use fast_stream::*;
#[path = "fast/stream/identity.rs"]
mod fast_stream_identity;
#[allow(unused_imports)]
pub use fast_stream_identity::*;
#[path = "format.rs"]
mod format;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/fast_array_whole.rs"]
mod tests_fast_array_whole;
#[allow(unused_imports)]
pub use format::*;
#[path = "jq_stdlib.rs"]
mod jq_stdlib;
#[allow(unused_imports)]
pub use jq_stdlib::*;
#[path = "jq_stdlib/math_time.rs"]
mod jq_stdlib_math_time;
#[allow(unused_imports)]
pub use jq_stdlib_math_time::*;
#[path = "jq_stdlib/recurse_paths.rs"]
mod jq_stdlib_recurse_paths;
#[allow(unused_imports)]
pub use jq_stdlib_recurse_paths::*;
#[path = "main.rs"]
mod main;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/language.rs"]
mod tests_language;
#[allow(unused_imports)]
pub use main::*;
#[path = "paths.rs"]
mod paths;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/path.rs"]
mod tests_path;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/path_generator.rs"]
mod tests_path_generator;
#[allow(unused_imports)]
pub use paths::*;
#[path = "paths/assign.rs"]
mod paths_assign;
#[allow(unused_imports)]
pub use paths_assign::*;
#[path = "paths/continuation.rs"]
mod paths_continuation;
#[allow(unused_imports)]
pub use paths_continuation::*;
#[path = "paths/edit.rs"]
mod paths_edit;
#[allow(unused_imports)]
pub use paths_edit::*;
#[path = "paths/recurse.rs"]
mod paths_recurse;
#[allow(unused_imports)]
pub use paths_recurse::*;
#[path = "paths/stage.rs"]
mod paths_stage;
#[allow(unused_imports)]
pub use paths_stage::*;
#[path = "paths/step.rs"]
mod paths_step;
#[allow(unused_imports)]
pub use paths_step::*;
#[path = "paths/update.rs"]
mod paths_update;
#[allow(unused_imports)]
pub use paths_update::*;
#[path = "plan.rs"]
mod plan;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/perf_mode_b.rs"]
mod tests_perf_mode_b;
#[allow(unused_imports)]
pub use plan::*;
#[path = "plan/flow.rs"]
mod plan_flow;
#[allow(unused_imports)]
pub use plan_flow::*;
#[path = "plan/ordered.rs"]
mod plan_ordered;
#[allow(unused_imports)]
pub use plan_ordered::*;
#[path = "plan/projection.rs"]
mod plan_projection;
#[allow(unused_imports)]
pub use plan_projection::*;
#[path = "query.rs"]
mod query;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/projection_owned_modules.rs"]
mod tests_projection_owned_modules;
#[allow(unused_imports)]
pub use query::*;
#[path = "query/diagnostics.rs"]
mod query_diagnostics;
#[allow(unused_imports)]
pub use query_diagnostics::*;
#[path = "query/modules.rs"]
mod query_modules;
#[allow(unused_imports)]
pub use query_modules::*;
#[path = "query/parser.rs"]
mod query_parser;
#[allow(unused_imports)]
pub use query_parser::*;
#[path = "query/primary.rs"]
mod query_primary;
#[allow(unused_imports)]
pub use query_primary::*;
#[path = "stack.rs"]
mod stack;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/read_origin.rs"]
mod tests_read_origin;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/scalar_eval.rs"]
mod tests_scalar_eval;
#[allow(unused_imports)]
pub use stack::*;
#[path = "stdlib.rs"]
mod stdlib;
#[allow(unused_imports)]
pub use stdlib::*;
#[path = "stdlib/collections_dates.rs"]
mod stdlib_collections_dates;
#[allow(unused_imports)]
pub use stdlib_collections_dates::*;
#[path = "stdlib/generators.rs"]
mod stdlib_generators;
#[allow(unused_imports)]
pub use stdlib_generators::*;
#[path = "stream.rs"]
mod stream;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/stdlib.rs"]
mod tests_stdlib;
#[allow(unused_imports)]
pub use stream::*;
#[path = "stream/input.rs"]
mod stream_input;
#[allow(unused_imports)]
pub use stream_input::*;
#[path = "stream/loose.rs"]
mod stream_loose;
#[allow(unused_imports)]
pub use stream_loose::*;
#[path = "stream/reader.rs"]
mod stream_reader;
#[allow(unused_imports)]
pub use stream_reader::*;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/strptime.rs"]
mod tests_strptime;
#[cfg(test)]
#[allow(non_snake_case)]
#[path = "tests/test_support.rs"]
mod tests_test_support;
#[path = "value.rs"]
mod value;
#[allow(unused_imports)]
pub use value::*;
#[path = "value/access.rs"]
mod value_access;
#[allow(unused_imports)]
pub use value_access::*;
#[path = "value/compare.rs"]
mod value_compare;
#[allow(unused_imports)]
pub use value_compare::*;
#[path = "value/object.rs"]
mod value_object;
#[allow(unused_imports)]
pub use value_object::*;
#[path = "value/tree.rs"]
mod value_tree;
#[allow(unused_imports)]
pub use value_tree::*;
#[path = "expanded/main.rs"]
mod expanded_main;
#[allow(unused_imports)]
pub use expanded_main::*;
#[path = "expanded/query.rs"]
mod expanded_query;
#[allow(unused_imports)]
pub use expanded_query::*;
