# hgrep

Port of Blood `bgrep` 0.1.9 (`apps/bgrep`): a recursive line searcher with the command line and output of
ripgrep 16. The code follows Blood's file by file. `pkg/regex` is [`heme-regex`](heme-regex.md) and `pkg/walk`
is [`heme-walk`](heme-walk.md).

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
- Windows is not supported. The functions that format Windows paths are ported because their tests run
  everywhere.

## Port map

| Blood (`apps/bgrep`) | Rust (`src`) | |
| --- | --- | --- |
| `alt.blood` | `alt.rs` | same |
| `alt/plan.blood` | `alt/plan.rs` | same |
| `alt/scan.blood` | `alt/scan.rs` | same |
| `cli.blood` | `cli.rs` | same |
| `cli/parse.blood` | `cli/parse.rs` | same; the help text is in `help.txt` |
| `engine.blood` | `engine.rs` | same |
| `file.blood` | `file.rs` | same |
| `file/decompress.blood` | `file/decompress.rs` | same, but external tools start through `std::process::Command`; the paths for Windows are gone or for tests only |
| `file/huge.blood` | `file/huge.rs` | same |
| `file/pread_par.blood` | `file/pread_par.rs` | same |
| `file/read.blood` | `file/read.rs` | same |
| `file/stream.blood` | `file/stream.rs` | same |
| `file/zip.blood` | `file/zip.rs` | same |
| `fragments.blood` | `fragments.rs` | same |
| `fragments/write.blood` | `fragments/write.rs` | same |
| `main.blood` | `app.rs` | same; `stat_time` reads the fields of `stat` by name |
| `output.blood` | `output.rs` | same |
| `output/body.blood` | `output/body.rs` | same |
| `output/context.blood` | `output/context.rs` | same |
| `output/multiline.blood` | `output/multiline.rs` | same |
| `output/render.blood` | `output/render.rs` | same |
| `pattern.blood` | `pattern.rs` | same |
| `prefilter.blood` | `prefilter.rs` | same |
| `prefilter/classes.blood` | `prefilter/classes.rs` | same |
| `prefilter/count.blood` | `prefilter/count.rs` | same |
| `prefilter/fold.blood` | `prefilter/fold.rs` | same |
| `prefilter/fold/pairs.blood` | `prefilter/fold/pairs.rs` | same |
| `prefilter/fold/unicode.blood` | `prefilter/fold/unicode.rs` | same |
| `prefilter/uni_fold.blood` | `prefilter/uni_fold.rs` | same |
| `search.blood` | `search.rs` | same |
| `search/human.blood` | `search/human.rs` | same |
| `search/literal.blood` | `search/literal.rs` | same |
| `search/multiline.blood` | `search/multiline.rs` | same |
| `search/regex.blood` | `search/regex.rs` | same |
| `walk/explicit.blood` | `walk/explicit.rs` | same |
| `walk/ignore.blood` | `walk/ignore.rs` | same |
| `walk/par_sched.blood` | `walk/par_sched.rs` | same |
| `walk/par.blood` | `walk/par.rs` | same |
| `walk/reorder_sink.blood` | `walk/reorder_sink.rs` | same |
| `walk/seq.blood` | `walk/seq.rs` | same; a frame closes its kept descriptor when it is dropped |
| `walk/types.blood` | `walk/types.rs` | same |
| `walk/unsorted.blood` | `walk/unsorted.rs` | same |
| `walk/workers.blood` | `walk/workers.rs` | same |
| `std.cli` | `args.rs` | rewritten: the option table and the split into options and operands |
| `std.os`, `std.sys` | `os.rs`, `sys.rs`, `readmap.rs` | rewritten on `libc` and Rust's `std`, only what bgrep calls |
| `std.sync`, `std.tasks` | `sync.rs`, `tasks.rs` | rewritten on Rust's `std`; workers are scoped threads instead of a pool |
| `std.path` | `path.rs` | rewritten, only what bgrep calls |
| `std.compress` | `compress.rs` | [`heme-compress`](heme-compress.md), Blood's decoders, translated. `flate2` and `ruzstd` only write inputs of tests |
| `std.hash` | `std_misc.rs` | `xxhash-rust` |
| `std.bytes`, `std.text`, `std.json`, `std.enc` | `std_misc.rs`, `heme-regex` | the SIMD searches are ported, the rest is Rust's `std` and `memchr` |
| `pkg/walk` | `walker.rs` | adapts `heme-walk` to the integer types used here |

Blood's names, comments and control flow are kept, so a function is found by its name. What follows from the
language:

- A `try` block is a closure that is called at once. A function that can fail in several ways returns an enum
  of those errors.
- `requires` clauses are assertions in every build, and release builds of this crate and `heme-regex` check for
  overflow (`Cargo.toml` in the root), as Blood does. In functions that Blood marks `@overflow(wrap)`, `+`, `-`,
  `*` and shifts by a variable are `wrapping_*`, so they never stop there either.
- `huge_search_serial_from_core` in `file/huge.rs` is changed by hand. When a line outgrows the read buffer, the
  buffer moves once to a block for the rest of the file, whose unread part takes no memory. Blood copies the line
  at every doubling. The sizes of the reads and the bytes they return are the same.
- `sys.rs` records before `main` whether `SIGPIPE` was ignored and whether stdout was closed, since Rust's
  runtime changes both. A closed pipe then ends the process by signal, and a closed stdout stays an error.

## Test map

450 of Blood's 451 tests are ported, one Rust test each, with the same inputs and expectations and a name made
from the original one. `tests/os.rs` adds the test of `mmap_ro_fd` from Blood's `std/os/fd_tests.blood`, since
that function is handwritten here.

| Blood | Tests | Rust (`src`) | Ported |
| --- | --- | --- | --- |
| `alt_perf_tests.blood` | 5 | `tests/alt_perf.rs` | 5 |
| `binary_tests.blood` | 65 | `tests/binary.rs` | 65 |
| `cli_path_fidelity_tests.blood` | 5 | `tests/cli_path_fidelity.rs` | 5 |
| `compression_tests.blood` | 42 | `tests/compression.rs` | 42 |
| `count_simd_tests.blood` | 13 | `tests/count_simd.rs` | 13 |
| `fragments_tests.blood` | 12 | `tests/fragments.rs` | 12 |
| `glob_not_tests.blood` | 2 | `tests/glob_not.rs` | 2 |
| `l1_bgrep_fast_tests.blood` | 14 | `tests/l1_bgrep_fast.rs` | 14 |
| `matching_tests.blood` | 83 | `tests/matching.rs` | 83 |
| `output_tests.blood` | 88 | `tests/output.rs` | 88 |
| `parallel_tests.blood` | 28 | `tests/parallel.rs` | 28 |
| `test_helpers_tests.blood` | 0 | `tests/test_helpers.rs` | 0 |
| `types_tests.blood` | 3 | `tests/types.rs` | 3 |
| `walk_tests.blood` | 91 | `tests/walk.rs` | 90 |

Not ported:

- "bgrep keep_dir_entry respects RawDirItem.hidden": the field holds the hidden attribute of Windows, which
  `heme-walk` does not have.

Parts that differ:

- Four tests of the parallel walk use Blood's model checker `pkg/verify`. `tests/verify.rs` has the parts they
  need: search of the whole state space, liveness under weak fairness, refinement against the real
  `WalkState`, and seeded runs (seeds 0 to 7). It does not shrink a failing run, and its
  state diagram leaves out the labels.
- "walk skips per-dir exists/stat probes" and "explicit CLI root symlinks" run on a real directory. The first
  no longer counts file system calls, because `heme-walk` calls the system directly.
- Blood's tests can run workers one after the other. `tasks.rs` does the same for tests that ask for it.
- `verify.property` runs its trials without shrinking a failure.
- Checks behind `target_os() == 2` are kept but only apply to Windows.

`tests/cli.rs` has 19 more tests on the built program for what the others cannot see: terminals, signals,
closed descriptors, file times, and equal output for every thread count. With `HEME_BLOOD_BIN` set it also
compares 150 random searches with bgrep.

## Verification

- 1,425 conformance cases against the pinned binary, all equal: every option, the regex dialects, ignore rules,
  NUL bytes, encodings, compressed input, configuration and argument errors.
- About 30,000 random searches with random patterns, flags, ignore trees and data gave bgrep's result, partly
  with overflow checks on.
- The 49 cases of the bconform suite against ripgrep give the same result for hgrep and bgrep, as do the
  manifest cases.
- The branches for Linux (mapped files, trusting short reads, stripes) do nothing on macOS. A build with them
  forced on passed the tests on macOS except seven that need `/proc` or names that are not UTF-8, which only
  Linux can run, and gave bgrep's output in random searches. The exceptions were mapped files with a NUL past
  64 KiB, which are read differently by design; with `--no-mmap` those matched as well.

## Performance

Release builds on an Apple M1 Max with macOS 27.0 that was busy with other work, so instructions and memory
say more than times. The data is that of `benchmarks/workloads/hgrep.toml`: a 100 MB log and 20,000 small files.
The smallest of at least five runs:

| Search | Instructions (M): hgrep / bgrep | Peak memory (MiB): hgrep / bgrep |
| --- | --- | --- |
| `-n needle big.log` | 216 / 261 | 7.6 / 9.3 |
| `-c REGEX big.log` | 1109 / 1271 | 5.9 / 7.9 |
| `-n REGEX big.log` | 1451 / 1661 | 8.6 / 10.5 |
| `-i needle big.log` | 150 / 206 | 4.2 / 5.8 |
| `--json needle big.log` | 218 / 268 | 7.7 / 9.1 |
| `-U 'needle café\n0' big.log` | 218 / 237 | 99 / 101 |
| `-U -c 'needle café\n0' big.log` | 204 / 194 | 98 / 100 |
| `needle tree` | 4797 / 4859 | 4.2 / 6.9 |
| `-i -n --sort path 'TIMEOUT handler' tree` | 4812 / 4855 | 4.9 / 7.6 |
| one small file | 18.8 / 17.7 | 2.5 / 3.8 |

About 1 million instructions of the small file are spent before the search: `-m0`, which searches nothing, shows
the same gap. An unused `libiconv` that Rust links accounts for 0.1 million. The rest is not explained.

### The regex-automata version

Up to commit `9bac0fa`, hgrep compiled patterns with `regex-automata` 0.4.19. Its DFA needs fewer instructions
than Blood's design, so it is worth another look once behavior no longer has to follow Blood's code. Measured
on the machine above, ten runs each, smallest value, output to `/dev/null`, with the pattern
`(error|warning) \w+ id=[0-9a-f]*ff\b` on `big.log`:

| Search | regex-automata version | hgrep now | bgrep |
| --- | --- | --- | --- |
| `-c`: instructions (M) | 530 | 1109 | 1271 |
| `-c`: CPU time (ms) | 70 | 90 | 110 |
| `-c`: peak memory (MiB) | 27.4 | 5.9 | 7.9 |
| `-n`: instructions (M) | 610 | 1451 | 1661 |
| `-n`: CPU time (ms) | 80 | 130 | 170 |
| `-n`: peak memory (MiB) | 29.6 | 8.6 | 10.5 |

CPU time has a resolution of 10 ms. The whole program differed, not only the engine. That version read a large
file in ranges of 1 MiB on several threads, so its memory does not say what the engine needs.
