# hcsv

Port of Blood `bcsv` 0.1.3 (`apps/bcsv`, `pkg/csv`): count, select, filter, slice, summarize, convert and index
CSV/TSV.

## How it works

`crates/heme-csv` holds two targets, split like upstream. The library `heme_csv` (`src/csv/`) is `pkg/csv`, and the
binary `hcsv` is `apps/bcsv`. The library offers all of `pkg/csv`, including the parts that `hcsv` does not need, so
those are public API rather than dead code.

- Input is read in 64 KiB pieces that usually end with a line. Memory stays flat except for the longest record.
- The scanner turns blocks of 64 bytes into masks of delimiters, quotes and line breaks. The running parity of the
  quotes tells which bytes are quoted. Irregular quotes, tight limits and the ends of the input go through the exact
  grammar, one record at a time, which also produces the error positions.
- A chunk without quotes goes through a pass of its own for each command: `filter` finds the value first and only
  then the record around it, `to-json` copies keys and values as 32-byte blocks, `to-tsv` replaces delimiters in
  place, `select` and `stats` skip masks without a wanted column.
- A chunk with quotes is projected: columns that a command does not need are never looked at.
- `--jobs` guesses record boundaries for `count`, `stats` and `index`, proves them, and otherwise reads serially.
- `index` writes a checksummed sidecar of row offsets. It is trusted only while size, times, inode, dialect and a hash
  of the first 4 KiB still match. The file format is upstream's; each tool reads the other's index.
- `stats` does the same floating-point operations in the same order as upstream, so results agree to the last bit.

## Port map

| Blood | Heme | State | Notes |
| --- | --- | --- | --- |
| `pkg/csv/csv.blood` | `csv/types.rs`, `cursor.rs`, `record.rs`, `rows.rs`, `write.rs` | same | |
| `pkg/csv/simd.blood` | `csv/scan.rs` | same | Upstream repeats the block walk for each kind of block because of its inlining limits; here one generic function is compiled for each kind |
| `pkg/csv/grammar.blood` | `csv/grammar.rs` | same | |
| `pkg/csv/mode.blood` | `csv/mode.rs` | same | Policy types became const parameters |
| `pkg/csv/escape.blood` | `csv/escape.rs` | same | On x86-64, moving selected bytes together is a loop: byte shuffles are not in the baseline |
| `pkg/csv/count.blood` | `csv/count.rs` | same | |
| `pkg/csv/stream.blood` | `csv/stream.rs`, `project.rs`, `count.rs` | same | |
| `std.simd` | [`heme-simd`](heme-simd.md), `csv/simd.rs` | same | `simd.rs` adds the running parity and masks by length |
| `std.bytes` searches | | replaced | `memchr` |
| `apps/bcsv/main.blood` | `main.rs`, `cli.rs`, `out.rs`, `host.rs`, `ops/stream.rs` | same | The option parser reproduces `std/cli` for these options |
| `apps/bcsv/index.blood` | `index.rs`, `ops/parallel.rs` | same | XXH64 from `xxhash-rust` |
| `apps/bcsv/ops/ops.blood` | `ops/columns.rs`, `ops/filter.rs` | same | |
| `apps/bcsv/ops/filter.blood` | `ops/filter.rs`, `ops/moments.rs`, `ops/stats.rs` | same | Shortest float digits come from `zmij` |
| `apps/bcsv/ops/json.blood` | `ops/json.rs` | same | |
| `apps/bcsv/ops/sinks.blood` | `ops/sinks.rs` | same | |
| `apps/bcsv/ops/sinks/plain.blood` | `ops/plain.rs` | same | |
| `apps/bcsv/ops/stream.blood` | `ops/stream.rs`, `ops/parallel.rs` | same | `std::thread::scope` in place of `std.tasks` |

Not ported: branches for Windows.

## Test map

| Blood | Tests | Heme | Ported |
| --- | --- | --- | --- |
| `pkg/csv/csv_tests.blood` | 27 | `src/csv/tests/csv_tests.rs` | 27 |
| `pkg/csv/stream_tests.blood` | 14 | `src/csv/tests/stream_tests.rs` | 14 |
| `pkg/csv/stream_cr_tests.blood` | 4 | `src/csv/tests/stream_cr_tests.rs` | 4 |
| `apps/bcsv/bcsv_tests.blood` | 83 | `src/tests/bcsv_tests.rs` | 83 |
| `apps/bcsv/cli_path_fidelity_tests.blood` | 1 | `src/tests/cli_path_fidelity_tests.rs` | 1 |

Input and expectations are upstream's, except for the name and version of the tool. What could not be kept inside of
these tests:

- Limits on executed steps (`@budget(max_steps)`): Rust has no such counter. The limits on heap allocations are
  checked with a counting allocator.
- `StreamState` is only tested at run time: its spill needs the heap, which Rust does not have at compile time.
- Simulated disks are temporary directories. Layers that replace standard streams, forbid reads or stand in for the
  parallel readers are fields of a fake `Host`.
- Seeded tests run with 24 fixed seeds.
- As upstream, the part about ill-formed file names runs only on Linux.

## Behavior worth knowing (same as bcsv)

- Quotes are lenient by default: `"a"b` is the plain text `"a"b`, and output doubles its quotes.
- CSV output uses LF and drops quotes that are not needed. A record with one empty field is written as `""`.
- `stats` ignores values that are not finite numbers. Results print the shortest digits that read back, with `.0` for
  integers and an exponent from 1e16 up and below 1e-4.
- Output is flushed in pieces of about 64 KiB. When an error comes early, stdout stays empty.
- When `slice` skips records with quoted line breaks, later error messages count each of them as one line.
- A closed stdout pipe exits with 0. `--completions SHELL` prints the help page.
- `to-json` reports a bad UTF-8 header only when a record follows.

## Differences

How much bcsv prints before an error depends on how its input pipe delivers data: one input gave 401,514 bytes, or
343,364 when it arrived in pieces of 20,000 bytes. hcsv always reads 64 KiB at a time and prints the same.

## Verification

- Conformance: `heme-conformance hcsv`. bconform has no suite for bcsv.
- `tests/cli.rs`: the binary itself, with real files, pipes, terminals and closed descriptors.
- Random comparison with bcsv: 17,000 small and 550 large inputs with every command, dialect and kind of damage,
  and 2,500 with wide records, long keys and long selectors. Exit code, stdout and stderr
  were equal, except for the case under Differences. In 160 random
  files both tools wrote identical indexes and read each other's (864 queries).
- Miri passes on the tests of the SIMD, unescape, record and chunk code (a selection, NEON only).
- Not checked: execution on Linux (it compiles for x86-64).

## Performance

CPU time (user + system) in ms on an Apple M-series machine under heavy other load, so provisional:

| Workload | bcsv | hcsv | Ratio | Before the port of the internals |
| --- | --- | --- | --- | --- |
| filter-plain | 27.9 | 27.1 | 0.97 | 1.13 |
| stats-quoted | 48.3 | 36.1 | 0.75 | 0.73 |
| select-quoted | 53.0 | 39.2 | 0.74 | 0.88 |
| to-json-plain | 32.6 | 31.2 | 0.96 | 1.59 |

Peak memory is 2 MiB (bcsv: 3 MiB). Over 21 commands on files with 900,000 records, hcsv used 0.47 to 0.96 times
the CPU cycles of bcsv, except for `count` and `slice` with quotes, which are even (1.01, 2% more instructions).
