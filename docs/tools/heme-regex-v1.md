# heme-regex-v1

The first port of the engine. It stays until the tools that use it are translated; then it goes away. New code uses [`heme-regex`](heme-regex.md).

The regular expression engine that `hgrep`, `hfd`, `hjq`, `hawk`, `hsed` and `hsd` share. It is a Rust
port of Blood's `pkg/regex` at the pinned commit, file by file, with the same names. It has no
dependencies.

## Use

Add the crate to the tool:

```toml
heme-regex = { package = "heme-regex-v1", path = "../heme-regex-v1", version = "0.1.0" }
```

A name in Blood is the same name here: `regex.Matcher.compile` is `Matcher::compile`, `regex.find_bytes` is
`find_bytes`, and a `T.f(x, ..)` whose first argument is a `T` is a method. Everything is exported from the
crate root, including `regex.ucd`. The other rules of the translation:

| Blood | Rust |
| --- | --- |
| `u64` | `usize`, for offsets, counts and 64-bit masks alike |
| `[u8]`, `buf<T>` or `Vec<T>` as a parameter | `&[u8]`, `&[T]` |
| `mut x: T` / `move x: T` | `&mut T` / `T` |
| `str` parameter / result | `&str` / `String` |
| `[str]` parameter | `&[String]` |
| `fails { Refused }` | `Result<_, Refused>`, where `Refused` has `from`, `to` and `why` |
| labeled options, `f(p, word: true)` | `f(p, CompileOptions { word: true, ..CompileOptions::default() })` |

### Search with an automaton

```rust
use heme_regex::{BudgetMode, CompileOptions, Matcher, Scratch, find_bytes, is_match_bytes};

let options = CompileOptions { budget: BudgetMode::Runtime, ..CompileOptions::default() };
let m = Matcher::compile(r"\w+@\w+", options)?;
is_match_bytes(&m, line);
find_bytes(&m, line);          // Option<Span>, half open

// Reuse the buffers in a loop.
let (mut scratch, mut spans) = (Scratch::new(), vec![]);
m.find_all_bytes_into_scratch(text, &mut scratch, &mut spans);
```

The spans are leftmost-longest when a flat DFA runs and leftmost-first when the ordered engine does. Set
`longest: true` for POSIX leftmost-longest on every path.

- `CompileOptions` also has `unicode: false` (bytes, like `rg --no-unicode`), `ucp` (Unicode POSIX classes,
  as in jq), `word` (`-w`) and `dialect` (`Default`, `PosixBre`, `PosixEre`).
- `budget: ConstBounded`, the default, refuses a pattern whose DFA grows too large. `Runtime` falls back to
  the ordered engine and allows much longer patterns.
- To inspect a pattern first, parse it once and share the tree: `parse_unicode`, `parse_runtime`,
  `parse_runtime_bytes`, `parse_runtime_lossy` (One True AWK's view of ill-formed UTF-8) or
  `parse_unicode_ucp`, then `Matcher::from_parsed(&parsed, options)`. `Parsed::info` returns the
  `PatternInfo` with required literals, anchors, `has_choice` and so on.

### Captures

```rust
let pike = pike_from_parsed(&parsed)?;
let mut work = pike.work();
if let Some(caps) = captures_bytes(&pike, &mut work, text, from) {
    caps.get(1);               // Option<Span>
    expand_template_into("$2:${name}", text, &caps, &mut out);
}
```

`find_first_bytes` returns only the leftmost-first span. `validate_template` and `template_needs_captures`
check a template beforehand. `Matcher::captures` is a shortcut for one search over a `&str`.

A program that replaces all matches first collects spans with `find_all_bytes_into_scratch` and then calls
`captures_bytes` at each start, as `bsed` and `blood-sd` do. When `PatternInfo::has_choice` is set, the DFA's
span can be longer than the ordered one, and the two must be reconciled (`dfa_resync_next` in `blood-sd`).

### PCRE

`compile_pcre_with(pattern, PcreOptions { .. })` returns a `PcreMatcher` for lookaround, backreferences and
atomic groups. `try_find_at`, `try_captures_at_scratch` and the other `try_` methods return
`Err(MatchLimitExceeded {})` when the step budget runs out; the plain ones answer "no match".
`needs_pcre(pattern)` tells whether a pattern needs this engine.

### Literals

`fast_lit_pair_new`, `fast_lit_find_from`, `fast_lit_replace_inplace` and the `fast_icase_` family search for
one literal. `Teddy::from_strs` and `from_bytes` handle 2 to 64 literals, `aho_build` more.

## x86-64

Blood builds for `x86-64-v3` and its programs do not start on older CPUs. This crate uses SSE2 by default and
looks 16 bytes up in a table with a loop unless SSSE3 is enabled for the build, which makes Teddy slow. Build
with `-C target-cpu=x86-64-v3` for Blood's baseline. AArch64 needs no flag.

## Performance

CPU time (user) on a 29 MB log with 600,000 lines, best of five runs on a loaded Apple M-series Mac. The
crate's `examples/throughput.rs` does the replacement that both Blood tools do for a pattern with groups, but
reads the file at once and discards the result, so the Blood figures include some work that it skips.

| Pattern | `bsed -E s///g` | `blood-sd` | heme-regex |
| --- | --- | --- | --- |
| `([a-z]+)=([0-9]+)( \|$)` | 913 ms | 817 ms | 522 ms |
| `(GET\|PUT) /([a-z]+)/([0-9]+)` | 747 ms | 699 ms | 623 ms |
| `(user)([0-9]+) ([A-Z]+)` | 584 ms | 511 ms | 456 ms |
| `([a-z]+)([0-9]+)` | 397 ms | 348 ms | 334 ms |

`([a-z]+)=([0-9]+)` takes Blood's tools only 12 ms and 4 ms, but not through `pkg/regex`: `bsed`
(`BrePivotPair` in `bre.blood`) and `blood-sd` (`pivot.blood`) recognize a separator between two classes and
search for the separator. Those paths belong to `hsed` and `hsd`.

## Port map

Every file is a full port of the one it names. The translation was made mechanically from Blood's syntax tree
and then corrected and formatted by hand, so the functions, their order and their comments correspond.

| Blood (`pkg/regex`) | Rust (`src`) | State |
| --- | --- | --- |
| `aho.blood` | `aho.rs` | same |
| `engine/literal.blood` | `engine/literal.rs` | same |
| `engine/parse_tree.blood` | `engine/parse_tree.rs` | same |
| `engine/run.blood` | `engine/run.rs` | same |
| `fast_lit.blood` | `fast_lit.rs` | same |
| `find/exact.blood` | `find/exact.rs` | same |
| `find/forward.blood` | `find/forward.rs` | same |
| `match.blood` | `matcher.rs` | same |
| `match/find.blood` | `matcher/find.rs` | same |
| `match/scan.blood` | `matcher/scan.rs` | same |
| `match/scan/loops.blood` | `matcher/scan/loops.rs` | same |
| `parse.blood` | `parse.rs` | same |
| `parse/analyze.blood` | `parse/analyze.rs` | same |
| `parse/classes.blood` | `parse/classes.rs` | same |
| `parse/escapes.blood` | `parse/escapes.rs` | same |
| `parse/posix.blood` | `parse/posix.rs` | same |
| `parse/sets.blood` | `parse/sets.rs` | same |
| `pattern.blood` | `pattern.rs` | same |
| `pcre.blood` | `pcre.rs` | same |
| `pcre/analyze.blood` | `pcre/analyze.rs` | same |
| `pcre/atoms.blood` | `pcre/atoms.rs` | same |
| `pcre/compile.blood` | `pcre/compile.rs` | same |
| `pcre/parse.blood` | `pcre/parse.rs` | same |
| `pcre/prefilter.blood` | `pcre/prefilter.rs` | same |
| `pcre/prefilter/extract.blood` | `pcre/prefilter/extract.rs` | same |
| `pcre/scan.blood` | `pcre/scan.rs` | same |
| `pcre/search.blood` | `pcre/search.rs` | same |
| `pcre/vm.blood` | `pcre/vm.rs` | same |
| `pike.blood` | `pike.rs` | same |
| `pike/compile.blood` | `pike/compile.rs` | same |
| `pike/search.blood` | `pike/search.rs` | same |
| `pike/template.blood` | `pike/template.rs` | same |
| `pike/vm.blood` | `pike/vm.rs` | same |
| `prefilter.blood` | `prefilter.rs` | same |
| `prefilter/extract.blood` | `prefilter/extract.rs` | same |
| `regex.blood` | `regex.rs` | same |
| `teddy.blood` | `teddy.rs` | same |
| `teddy/batch.blood` | `teddy/batch.rs` | same |
| `teddy/build.blood` | `teddy/build.rs` | same |
| `teddy/extract.blood` | `teddy/extract.rs` | same |
| `teddy/prefilter.blood` | `teddy/prefilter.rs` | same |
| `teddy/scan.blood` | `teddy/scan.rs` | same |
| `ucd/scripts.blood` | `ucd/scripts.rs` | same |
| `ucd/ucd.blood` | `ucd/ucd.rs` | same |
| `ucd/unicode16_props.blood` | `ucd/unicode16_props.rs` | same |
| `std/bytes/set.blood` | `bytes/set.rs` | same |
| `std/bytes/ops.blood` | `bytes/ops.rs` | same, only the searches the engine uses |
| other `std` helpers | `bytes.rs` | replaced by Rust's `core` and `std` |
| `std.simd` | [`heme-simd`](heme-simd.md) | same; its byte vectors are exported again, for `hgrep` |

Differences that follow from the language:

- `requires` clauses are assertions in every build, and the workspace turns on overflow checks for release
  builds of this crate, as Blood does.
- In functions that Blood marks `@overflow(wrap)`, `+`, `-`, `*` and shifts by a variable are `wrapping_*`.
- `lead_exact_eq` is `#[inline(always)]`, not `@inline`, because rustc did not inline it.
- Lowercasing and whitespace of a single scalar use Rust's Unicode version. The engine's own tables are the
  ported UCD 16.0.0 ones.

## Test map

All 410 of Blood's tests are ported, one Rust test each, with the same inputs and expectations and a name made
from the original one.

`tests/utf8.rs` outside of `src` checks where broken UTF-8 is reported.

| Blood | Tests | Rust | Ported |
| --- | --- | --- | --- |
| `aho_tests.blood` | 6 | `tests/aho.rs` | 6 |
| `compile_options_tests.blood` | 8 | `tests/compile_options.rs` | 8 |
| `fast_lit_tests.blood` | 8 | `tests/fast_lit.rs` | 8 |
| `l2_regex_fast_tests.blood` | 24 | `tests/l2_regex_fast.rs` | 24 |
| `parse_bounds_tests.blood` | 5 | `tests/parse_bounds.rs` | 5 |
| `pike_perf_tests.blood` | 5 | `tests/pike_perf.rs` | 5 |
| `posix_dialect_tests.blood` | 6 | `tests/posix_dialect.rs` | 6 |
| `regex_literal_tests.blood` | 2 | `tests/regex_literal.rs` | 2 |
| `regex_offset_sink_tests.blood` | 4 | `tests/regex_offset_sink.rs` | 4 |
| `regex_pcre_tests.blood` | 116 | `tests/regex_pcre.rs` | 116 |
| `regex_pike_tests.blood` | 25 | `tests/regex_pike.rs` | 25 |
| `regex_prefilter_tests.blood` | 3 | `tests/regex_prefilter.rs` | 3 |
| `regex_run_tests.blood` | 14 | `tests/regex_run.rs` | 14 |
| `regex_teddy_tests.blood` | 17 | `tests/regex_teddy.rs` | 17 |
| `regex_tests.blood` | 92 | `tests/regex.rs` | 92 |
| `ucd_scripts_tests.blood` | 6 | `tests/ucd_scripts.rs` | 6 |
| `unicode16_props_tests.blood` | 7 | `tests/unicode16_props.rs` | 7 |
| `v014_parity_tests.blood` | 15 | `tests/v014_parity.rs` | 15 |
| `v015_regex_parity_tests.blood` | 16 | `tests/v015_regex_parity.rs` | 16 |
| `v016_bytes_tests.blood` | 6 | `tests/v016_bytes.rs` | 6 |
| `v016_pcre_regex_tests.blood` | 7 | `tests/v016_pcre_regex.rs` | 7 |
| `v017_issue250_tests.blood` | 4 | `tests/v017_issue250.rs` | 4 |
| `v018_regex_fix_tests.blood` | 14 | `tests/v018_regex_fix.rs` | 14 |

- Allocation limits are checked with a counting allocator, so the numbers refer to Rust's allocations. The
  five helpers that Blood marks `@budget(max_heap_allocs: 0)` run in `heap_budget(0, ..)`.
- `teddy differential fuzz parity ..` draws its inputs from the same generator family but not the same tape as
  Blood's `verify.property`, and does not shrink a failure.
- `pcre2 paren nesting cap ..` runs on an 8 MiB stack, as a program's main thread would, because unoptimized
  frames are larger than Blood's.
