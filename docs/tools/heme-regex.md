# heme-regex

The regular expression engine of Blood's tools: `pkg/regex` at the pinned commit, translated by `blood2rs`. Only
`Cargo.toml` and the head of `src/lib.rs` are written by hand. Never edit the rest: change the translator and run it again.

## Use

```toml
heme-regex = { path = "../heme-regex", version = "0.1.0" }
heme-rt = { path = "../heme-rt", version = "0.1.0" }
```

A name in Blood is the same name here: `regex.Matcher.compile` is `Matcher::compile`, `regex.find_bytes` is `find_bytes`,
and a function `T.f(x, ..)` whose first argument is a `T` is a method. Everything public is exported from the crate root.
Offsets and counts are `u64`, as in Blood. Labelled options are a struct: `f(p, word: true)` is
`f(p, CompileOptions { word: true, ..CompileOptions::default() })`.

Arithmetic stops on overflow, except in the functions that Blood marks `@overflow(wrap)`. A workspace that builds this
crate needs `overflow-checks = true` for it in the release profile.

## Tests

| Upstream | Rust | Tests |
| --- | --- | --- |
| `aho_tests.blood` | `tests/aho.rs` | 6 |
| `compile_options_tests.blood` | `tests/compile_options.rs` | 8 |
| `fast_lit_tests.blood` | `tests/fast_lit.rs` | 8 |
| `l2_regex_fast_tests.blood` | `tests/l2_regex_fast.rs` | 24 |
| `parse_bounds_tests.blood` | `tests/parse_bounds.rs` | 5 |
| `pike_perf_tests.blood` | `tests/pike_perf.rs` | 7 |
| `posix_dialect_tests.blood` | `tests/posix_dialect.rs` | 6 |
| `regex_literal_tests.blood` | `tests/regex_literal.rs` | 2 |
| `regex_offset_sink_tests.blood` | `tests/regex_offset_sink.rs` | 4 |
| `regex_pcre_tests.blood` | `tests/regex_pcre.rs` | 116 |
| `regex_pike_tests.blood` | `tests/regex_pike.rs` | 28 |
| `regex_prefilter_tests.blood` | `tests/regex_prefilter.rs` | 5 |
| `regex_run_tests.blood` | `tests/regex_run.rs` | 14 |
| `regex_teddy_tests.blood` | `tests/regex_teddy.rs` | 17 |
| `regex_tests.blood` | `tests/regex.rs` | 92 |
| `ucd_scripts_tests.blood` | `tests/ucd_scripts.rs` | 6 |
| `unicode16_props_tests.blood` | `tests/unicode16_props.rs` | 7 |
| `v014_parity_tests.blood` | `tests/v014_parity.rs` | 15 |
| `v015_regex_parity_tests.blood` | `tests/v015_regex_parity.rs` | 16 |
| `v016_bytes_tests.blood` | `tests/v016_bytes.rs` | 6 |
| `v016_pcre_regex_tests.blood` | `tests/v016_pcre_regex.rs` | 7 |
| `v017_issue250_tests.blood` | `tests/v017_issue250.rs` | 4 |
| `v018_regex_fix_tests.blood` | `tests/v018_regex_fix.rs` | 16 |
| `word_boundary_tests.blood` | `tests/word_boundary.rs` | 3 |
| `re2_vectors_tests.blood` | `tests/re2_vectors.rs` | 7 |
| `pcre_prefilter_tests.blood` | `tests/pcre_prefilter.rs` | 5 |
| `aho_word_list_tests.blood` | `tests/aho_word_list.rs` | 9 |

443 upstream tests, 0 without a passing Rust test, 0 Rust tests without an upstream test

The titles of the tests are the names of the Rust functions, in snake case.

## Checks

How the translation was compared with Blood, on macOS ARM64. Every line gives what was compared and what was not.

| Check | Compared | Not compared |
| --- | --- | --- |
| Intermediate code (LLVM IR of Blood, MIR of Rust): calls, constants, widths, checks for overflow and bounds | 945 functions, 0 differences | 9 functions that Blood puts in place everywhere, read by hand |
| The same: arguments of calls | 3,234 calls, 0 differences | the value of 5,302 of 9,724 arguments is not known there |
| Source against source: names and numbers in each argument of each call (`args.py`) | 6,936 of 8,447 calls, 0 differences | 1,511: 1,330 have at most one argument, 181 were read by hand or have arguments that cannot be exchanged |
| Source against source: conditions (`conds.py`) | 954 functions, 0 differences | 0 |
| SIMD operations, value by value with Blood | 27 kinds | x86-64 is only read, not run |

In a copy with two arguments exchanged, `args.py` noticed 200 of 200. In 39 functions of both crates the
number of single operations differs; each was read, and each has a reason in how Blood or Rust puts a library call in place.

## x86-64

Blood builds for `x86-64-v3` and its programs do not start on older CPUs. This crate uses SSE2 by default and looks
16 bytes up in a table with a loop unless SSSE3 is enabled for the build, which makes Teddy slow. Build with
`-C target-cpu=x86-64-v3` for Blood's baseline. AArch64 needs no flag.
