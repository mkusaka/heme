# hcsv

Port of Blood `bcsv` 0.1.3 (`apps/bcsv`, `pkg/csv`): count, select, filter, slice, summarize, convert and index
CSV/TSV.

## How bcsv works

- Input is read in 64 KiB pieces that usually end with a line. Memory stays flat except for the longest record.
- 64-byte SIMD blocks give masks of delimiters, quotes and line breaks. A prefix XOR of the quote mask tells what
  is quoted. Pieces without quotes take separate fast paths for each command.
- Irregular quotes fall back to an exact record grammar, which also produces the error positions.
- `--jobs` guesses record boundaries for `count`, `stats` and `index`, proves them, and otherwise reads serially.
- `index` writes a checksummed sidecar of row offsets. It is trusted only while size, times, inode, dialect and a
  hash of the first 4 KiB still match.

## How hcsv works

- `parse.rs`: one exact parser, and one SIMD index (NEON or SSE2) of separator positions for regular records.
  Every command reads fields through the same `Record` trait, whichever parser found them. A property test
  compares the two parsers.
- `stream.rs`: reads, carries unfinished records over, skips comments, and picks the parser.
- `sinks.rs`: the commands. `filter` with `==` or `contains` searches for the value first and only splits lines
  that contain it, as long as hits are rare. `count` and rows outside a `slice` are only counted.
- `number.rs`: the same floating-point operations in the same order as upstream, so `stats` agrees to the last
  bit, also with `--jobs`.
- `sidecar.rs`: the same file format. Each tool reads the other's index.

## Behavior worth knowing (same as bcsv)

- Quotes are lenient by default: `"a"b` is the plain text `"a"b`, and output doubles its quotes.
- CSV output uses LF and drops quotes that are not needed. A record with one empty field is written as `""`.
- `stats` ignores values that are not finite numbers. Results print the shortest digits that read back, with `.0`
  for integers and an exponent from 1e16 up and below 1e-4.
- Output is flushed in pieces of about 64 KiB. When an error comes early, stdout stays empty.
- A closed stdout pipe exits with 0. `--completions SHELL` prints the help page.
- `to-json` reports a bad UTF-8 header only when a record follows.

## Differences

- `slice --start N` with quoted line breaks before row N: bcsv counts skipped records instead of lines in later
  error messages. hcsv prints the physical line (conformance case `slice-error-line`).

## Verification

- Conformance: `heme-conformance hcsv`. bconform has no suite for bcsv.
- `tests/cli.rs`: sidecar freshness and equivalence, `--jobs`, records across read boundaries, pipes, terminals,
  closed descriptors.
- Random comparison with bcsv (all commands, dialects, malformed input, bad UTF-8): 19,500 small and 660
  large runs; the only differences found were fixed or are listed above. In 160 random files both tools wrote
  identical indexes and read each other's.
- Miri passes on the SIMD, copy and index code.
- Performance is provisional: measured under heavy load, hcsv was faster on quoted input for `select`, `filter`
  and `stats`, and slower on plain input for `to-json`, `select` and dense `filter`.
- Not checked: execution on Linux (it compiles for x86-64).
