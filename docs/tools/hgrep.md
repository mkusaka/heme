# hgrep

Port of Blood v0.0.28's `bgrep` 0.1.9 (`apps/bgrep`): a recursive line searcher with the command line and output of ripgrep 16, translated by
`blood2rs`. Only `Cargo.toml`, `src/bin.rs`, `src/own_tests.rs`, `src/tests/verify.rs`, the head and the end of `src/root.rs`, and the places under
"Hand edits" are written by hand. Each file of Blood is the Rust file of the same name: `walk/par.blood` is `src/walk/par.rs`, and
`walk_tests.blood` is `src/tests/walk.rs`. The regular expressions are [`heme-regex`](heme-regex.md), the walk is
[`heme-walk`](heme-walk.md), the decoders for `-z` are [`heme-compress`](heme-compress.md), and the options are read with
[`heme-cli`](heme-cli.md). The first port, which was corrected by hand, is at the tag `before-conversion`.

## How it works

- A pattern becomes one of four engines: a single literal, a set of literals, a DFA with required-literal
  prefilters, or a backtracking machine for `-P`. Literal scans use SIMD on the two rarest bytes.
- A small file is read in one call. Modes that can stop early stream 64 KiB at a time. A named file of 2 MiB or
  more is cut into windows of up to 256 KiB, which threads read with `pread` and which print in order. Their
  buffers are reused, so memory does not grow with the file. Only `-U` needs the whole file.
- An unsorted walk gives every worker its own stack of directories and lets idle workers steal. A sorted one
  hands finished pieces to a reorder buffer with a hard cap, so output stays in order and in bounded memory.
- Directories and files are opened relative to an open directory. On macOS `getattrlistbulk(2)` returns names,
  kinds and sizes in one call where a mode can use them.
- `--cache` stores, per file, which followers of up to eight chosen byte pairs occur, plus snapshots of whole
  directory listings. Later unsorted searches skip files that cannot match. The file format is Blood's.
- `-z` decodes gzip and zstd in process and runs `bzip2`, `xz`, `lz4` or `uncompress` for the rest.

## NUL bytes

What a file with a NUL prints depends on how ripgrep would have read it, and bgrep reproduces that:

- A walked file stops at its first NUL. Complete lines in earlier 64 KiB blocks still print, followed by a
  warning when any of them matched.
- A named file prints text up to the read buffer that receives the NUL, then a notice if anything else matches.
  The buffer rolls to its last line end and triples when one line fills it.
- On Linux a few named files count as memory-mapped: only their first 64 KiB is checked, and later NULs matter
  only on lines that would print. `--mmap` and `--no-mmap` choose. macOS never maps, as in ripgrep.

## Behavior worth knowing (same as bgrep)

- Ignore sources rank by kind before depth: `.rgignore`, `.ignore`, `.gitignore`, `.git/info/exclude`, then
  the global file.
- An empty match that touches the end of the previous match is dropped, and empty matches step by one byte,
  even inside a multi-byte character.
- `-w` requires valid UTF-8 non-word characters on both sides, so `\x80foo` is not a word match.
- `-q` skips the walk's order, and with `--stats` or `--json` it still searches everything.
- `-m 0` exits with 1 without reading anything.
- `--completions SHELL` prints the help page.
- `-z` finishes decoding after `-l` found a match, so a damaged archive is still reported.
- A parallel walk leaves some separators between files out of the `bytes printed` statistic, and which ones
  changes from run to run. The blank lines between files of `-p` can vary in the same way.

## Differences

- `--version` and the first line of `--help` carry hgrep's own version. The help names `HGREP_CACHE`.
- `HGREP_CONFIG_PATH`, `HGREP_CACHE`, `HGREP_NO_CACHE` and `HGREP_CACHE_DIR` are read first. bgrep's names
  still work. The default cache directory is called `hgrep`.
- Windows is not supported. The code for it is there as in Blood, and its tests run everywhere.

## Hand edits

`scripts/blood2rs/edits/hgrep.patch` has them line by line.

| File | Places | Why |
| --- | --- | --- |
| `file/decompress.rs` | 12 | `unsafe` with its reason around the calls that prepare and start `bzip2`, `xz`, `lz4` or `uncompress`; a statement that is never reached, as in Blood |
| `file/decompress.rs` | 5 | Borrows: the buffer leaves the stream while the decoder reads it |
| `output/context.rs`, `output/multiline.rs`, `walk/ignore.rs` | 3 | Borrows |
| `cli/parse.rs`, `fragments.rs` | 6 | The name of the language in the help. `HGREP_*` is read before `BGREP_*` |
| `tests/expanded_parallel.rs` | 5 | A type that stands only in the source; borrows |
| `tests/cli_path_fidelity.rs`, `tests/walk.rs` | 2 | A branch that must not come ends in `panic!`; a constant text |

## Test map

All of Blood's 468 tests are translated and run, each with the inputs and expectations of Blood.

| Blood | Rust (`src`) | Tests |
| --- | --- | ---: |
| `alt_perf_tests.blood` | `tests/alt_perf.rs` | 5 |
| `binary_tests.blood` | `tests/binary.rs` | 71 |
| `cli_path_fidelity_tests.blood` | `tests/cli_path_fidelity.rs` | 6 |
| `compression_tests.blood` | `tests/compression.rs` | 41 |
| `count_simd_tests.blood` | `tests/count_simd.rs` | 15 |
| `fragments_tests.blood` | `tests/fragments.rs` | 13 |
| `glob_not_tests.blood` | `tests/glob_not.rs` | 2 |
| `l1_bgrep_fast_tests.blood` | `tests/l1_bgrep_fast.rs` | 14 |
| `matching_tests.blood` | `tests/matching.rs` | 84 |
| `output_tests.blood` | `tests/output.rs` | 93 |
| `parallel_tests.blood` | `tests/parallel.rs` | 28 |
| `test_helpers_tests.blood` | `tests/test_helpers.rs` | 0 |
| `types_tests.blood` | `tests/types.rs` | 3 |
| `walk_tests.blood` | `tests/walk.rs` | 93 |

Four tests of the parallel walk use Blood's model checker `pkg/verify`, which is not translated. `tests/verify.rs` has
the part that they need under the same names, by hand: search of the whole state space, liveness under weak fairness, refinement against the real
`WalkState`, seeded runs, and the state diagram. It does not make a run that fails shorter, has no limits for a search, and does not keep the way to a
broken state. `heme-rt` runs the `verify.property` check and three `prop` tests (two SIMD count oracles and a seeded parallel schedule).
The schedule test uses `Spec.walk` instead of the old fixed-length campaign. Each of 128 trials draws a length from 0 to 24, then a root
if there is more than one, then each action from the same tape. The walk checks the initial state and every resulting state.
`blood2rs` therefore gives 12 messages about names of `verify` for this package; `tests/verify.rs` defines all of them. A 13th says that the name of
the error `cli.Usage` is gone from `format_type_list_for_argv_bytes`: that function makes `None` of every error of this call, and `Usage` is the only one.

Added tests: `src/own_tests.rs` has one about spaces in the configuration file. `tests/cli.rs` has 19 on the built program for what the others cannot
see: terminals, signals, closed descriptors, file times, and equal output for every thread count. With `HEME_BLOOD_BIN` set it also compares 150 random
searches with bgrep.

## Verification

- Four `bconform-bin-*` cases use `--no-mmap` for portable goldens. With the original arguments, Blood and Heme both print `BM` before the binary notice on macOS but only the notice on Linux: the initial three-byte read ends just before NUL, whereas a mapping sees it immediately. `named_binary_default_mapping_at_first_read_boundary` checks the original arguments on each OS.
- All 1,425 conformance cases passed on macOS ARM64 and Linux ARM64 against both the v0.0.28 golden and the live `bgrep` binary: every option, the regex dialects, ignore rules, NUL bytes, encodings, compressed
  input, configuration and argument errors.
- Random searches with random patterns, flags, ignore trees, data and damaged archives gave bgrep's result.

## Performance

Before the v0.0.28 update: 264 combinations of searches and inputs against `bgrep`, three runs each on a loaded Apple M-series Mac, with the release profile of this repository.
Every output was the same. Times are left out, because the load changes them.

| `hgrep` / `bgrep` | Geometric mean | Largest | Over 1.10 |
| --- | --- | --- | --- |
| Instructions | 0.83 | 1.13 | 3 |
| Instructions, first port | 0.90 | 1.21 | 16 |
| Peak memory | 0.76 | 1.00 | |
| Peak memory, first port | 0.75 | 1.00 | |

The three are searches for `\w+` on lines of three lengths, where nearly every line matches (25 runs each):

| Input | Instructions (M): hgrep / bgrep | | CPU time |
| --- | --- | --- | --- |
| short lines | 197 / 175 | 1.13 | 0.94 |
| wide lines | 268 / 242 | 1.11 | 0.94 |
| long lines | 258 / 228 | 1.13 | 0.93 |

A profile of `hgrep` on such lines shows most of the time in the system's `memmove`, then in `engine_run::run_find` of `heme-regex`, in the scan for the first
byte that can start a match, and in `drive_regex_whole_buf`. It was not compared with one of `bgrep` function by function, so the cause of the difference is
not known.

### The regex-automata version

Up to commit `9bac0fa`, hgrep compiled patterns with `regex-automata` 0.4.19. Its DFA needs fewer instructions
than Blood's design, so it is worth another look once behavior no longer has to follow Blood's code. Measured
on the machine above, ten runs each, smallest value, output to `/dev/null`, with the pattern
`(error|warning) \w+ id=[0-9a-f]*ff\b` on `big.log`:

| Search | regex-automata version | the first port with `heme-regex-v1` | bgrep |
| --- | --- | --- | --- |
| `-c`: instructions (M) | 530 | 1109 | 1271 |
| `-c`: CPU time (ms) | 70 | 90 | 110 |
| `-c`: peak memory (MiB) | 27.4 | 5.9 | 7.9 |
| `-n`: instructions (M) | 610 | 1451 | 1661 |
| `-n`: CPU time (ms) | 80 | 130 | 170 |
| `-n`: peak memory (MiB) | 29.6 | 8.6 | 10.5 |

CPU time has a resolution of 10 ms. The whole program differed, not only the engine. That version read a large
file in ranges of 1 MiB on several threads, so its memory does not say what the engine needs.
