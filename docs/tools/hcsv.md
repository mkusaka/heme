# hcsv

Port of `bcsv` 0.1.3 (`apps/bcsv`, which uses `pkg/csv`) at the pinned commit, translated by `blood2rs`: count, select, filter, slice,
summarize, convert and index CSV and TSV. The reference is Blood v0.0.28. Only the two `Cargo.toml`, the heads of `src/root.rs` and
`src/lib.rs`, and `src/bin.rs` are written by hand. Each file of Blood is the Rust file of the same name; `src/expanded` holds what
Blood's derives stand for.

There are two crates, as in Blood: `heme-csv-lib` (library `heme_csv_lib`) is `pkg/csv`, and `heme-csv` (program `hcsv`) is `apps/bcsv`.

## Blood's design

- Input is read in 64 KiB pieces. Memory stays flat except for the longest record.
- The scanner turns blocks of 64 bytes into masks of delimiters, quotes and line breaks. The running parity of the
  quotes tells which bytes are quoted. Irregular quotes, tight limits and the ends of the input go through the exact
  grammar, one record at a time, which also produces the error positions.
- A chunk without quotes goes through a pass of its own for each command. A chunk with quotes is projected: columns that a
  command does not need are never looked at.
- `--jobs` guesses record boundaries for `count`, `stats` and `index`, proves them, and otherwise reads serially. Workers now use the shared file service for positional reads.
- `stats` scales compensated sums as well as second moments to avoid intermediate overflow. `filter` preserves unsigned 64-bit integer ordering. `select` quotes a leading UTF-8 BOM when needed to keep it in the first field.
- `index` writes a checksummed sidecar of row offsets. It is trusted only while size, times, inode, dialect and a hash
  of the first 4 KiB still match.

## Behaviour kept from Blood

- Quotes are lenient by default: `"a"b` is the plain text `"a"b`, and output doubles its quotes.
- CSV output uses LF and drops quotes that are not needed. A record with one empty field is written as `""`.
- `stats` ignores values that are not finite numbers. Results print the shortest digits that read back, with `.0` for
  integers and an exponent from 1e16 up and below 1e-4.
- Output is flushed in pieces of about 64 KiB. When an error comes early, stdout stays empty.
- How much is printed before an error depends on how a pipe delivers the input. With the same input, two runs of either
  program can print different amounts before the same message.
- When `slice` skips records with quoted line breaks, later error messages count each of them as one line.
- A closed stdout pipe exits with 0. `--completions SHELL` prints the help page.
- `to-json` reports a bad UTF-8 header only when a record follows.

## Differences

- The program calls itself `hcsv`, and `--version` gives the version of the package.
- The simulated file system of Blood's tests is translated too, so the tests do not touch real files where Blood's do not.
- Closed standard streams: see "Closed standard streams" in `heme-rt.md`.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `pkg/csv/count_tests.blood` | `heme-csv-lib/src/tests/count.rs` | 16 |
| `pkg/csv/csv_tests.blood` | `heme-csv-lib/src/tests/csv.rs` | 13 |
| `pkg/csv/escape_tests.blood` | `heme-csv-lib/src/tests/escape.rs` | 7 |
| `pkg/csv/grammar_tests.blood` | `heme-csv-lib/src/tests/grammar.rs` | 10 |
| `pkg/csv/projected_tests.blood` | `heme-csv-lib/src/tests/projected.rs` | 6 |
| `pkg/csv/stream_tests.blood` | `heme-csv-lib/src/tests/stream.rs` | 16 |
| `apps/bcsv/bcsv_tests.blood` | `heme-csv/src/tests/bcsv.rs` | 88 |
| `apps/bcsv/cli_path_fidelity_tests.blood` | `heme-csv/src/tests/cli_path_fidelity.rs` | 1 |

157 upstream tests, all translated. Limits of the translation:

- `@budget(max_steps)` uses the runtime's instruction counter where available, not Blood interpreter steps. The limits on heap allocations are checked.
- `@budget(max_buffer_copies: 0)` (3 places): Blood counts the copies it makes when a program changes a constant buffer, and
  Rust has nothing like it. All three also have `max_heap_allocs: 0`, which is checked, and a copy of a `Vec` always allocates.
- A failing `for_each_row` visitor records the first error and skips later callbacks while the scanner finishes. The scanner has no deferred action or caller-visible mutation, and the visitor error takes priority.

## Hand edits

`edits/csv.patch` runs the five `SHIFTED` cases in the grammar test rather than at compile time: Rust's derived `Error` equality is not const. The inputs and comparisons are unchanged.

## Checks

Blood v0.0.28, macOS ARM64:

- `python3 scripts/blood2rs/edits.py check csv hcsv`: 24 generated files, 0 lines differ after applying the patch.
- `cargo test -p heme-csv-lib -p heme-csv -- --test-threads=1`: 68 library tests, 89 application tests and 10 CLI integration tests passed, none ignored.
- Cross-platform conformance and performance have not been rechecked for this version.

Earlier checks against Blood v0.0.25:

| Check | Where | Result |
| --- | --- | --- |
| Upstream tests | Linux x86-64 and ARM64, macOS ARM64 | all pass |
| `tests/cli.rs` of the first port: 10 tests of indexes, pipes, terminals, closed descriptors | the same three | all pass |
| `conformance/cases/hcsv.toml` with `bcsv` run beside it | the same three | 605 of 605 |
| Random files, commands, dialects and damage against `bcsv` | the same three | 300 runs in all, 0 differences |
| Numbers at the edges (`stats`, `filter`) against `bcsv` | the same three | 10,200 runs in all, together with `hsort`, 0 differences |
| Combinations of commands and inputs of the measurement below | macOS ARM64 | 494, 0 differences in the output |
| What the translator reads and does not use (`reads.py`) | | nothing without a reason |

Not done: the comparison of the intermediate code of both compilers, which `hsed` has. The parallel parts run on the
hand-written runtime of `heme-rt`, not on a translation of Blood's.

## Performance (Blood v0.0.25)

494 combinations of commands, options and inputs against `bcsv` on a loaded Apple M-series Mac, with the
release profile of this repository. Every output was the same. Times are left out, because the load changes them.

| `hcsv` / `bcsv` | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.89 | 0.90 | 1.09 |
| Peak memory | 0.83 | 0.83 | 0.92 |

The largest is `filter` with `>` on records of uneven length. It is the only combination that needs more instructions than `bcsv`.

The first port is at the tag `before-conversion`.
