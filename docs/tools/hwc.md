# hwc

Port of Blood `bwc` 0.1.0 (`apps/bwc`): newline, word, character, byte and display-width counts.

## How bwc works

- One pass over 256 KiB reads with 64-byte vector blocks; invalid UTF-8 falls back to a scalar walker.
- `-c` on a regular file, and `-m` in the single-byte locale, answer from `fstat`. A seekable stdin is
  moved to its end.
- Regular files of 8 MiB or more are split into up to four stripes read with `pread`, not `mmap`.
- `LC_ALL`, `LC_CTYPE`, `LANG` in that order decide the encoding. Only an explicit UTF-8 codeset means
  UTF-8.
- The column width is fixed from the input sizes before reading, as in GNU `wc`.

## How hwc works

- `count.rs` reads blocks of 64 bytes once and keeps what the options ask for: newlines, sequence starts, words and
  the widest line. `count/words.rs`, `width.rs` and `max_line.rs` hold the parts. On x86-64 the same code runs with
  AVX2 when the processor has it.
- A chunk never ends inside a UTF-8 sequence: the unfinished tail moves to the next read.
- `input.rs` splits regular files of 8 MiB or more into up to four stripes that are read with `pread`. A size change
  during the scan falls back to reading in order.
- `width_table.rs` was measured from the pinned binary: `bwc -L` was run for every scalar value.
- `main` is the C entry point, because the Rust runtime reopens closed descriptors as `/dev/null` and
  would hide a closed stdout or stdin.

## Differences

- Shell completion functions are called `_hwc_complete`. The runner rewrites the name before comparing.

Differences from GNU `wc` are the ones bwc has: `-- -` names a file, unassigned scalars have the UAX #11
width, `--files0-from`, `--total` and `--debug` are rejected, and `POSIXLY_CORRECT` is ignored.

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `count.blood`, `count/*.blood` | `count.rs`, `count/*.rs`, `simd.rs` | same | Blood's masks for wide characters are built from `width_table.rs` |
| `main.blood`: stripes, `fstat` answers, locale | `input.rs`, `main.rs` | same | |
| `count.blood`: `fstatfs` check on Linux | `input.rs`: `is_pseudo` | same | |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |

## Test map

Every ported test is one Rust test with the same input and checks, named after the original.

| Blood test file | Tests | Rust files | Ported | Not ported |
|---|---|---|---|---|
| `apps/bwc/bwc_tests.blood` | 92 | `src/count/bwc_tests.rs` (64), `src/input/bwc_tests.rs` (13), `src/bwc_tests.rs` (8), `tests/bwc_exec.rs` (7) | 92 | 0 |
| `apps/bwc/fixtures/mmap_table_user_tests.blood` | 1 | - | 0 | 1 |

- The test of the completion scripts is in two parts, since only an integration test can look at standard output.
- The fixture test is about `std.MmapTable`, a type of Blood's library that `bwc` does not use.
- Helpers in `src/count/bwc_tests.rs` give the functions here the shapes of the original ones. `scan_wide` leaves the
  saturating additions to its caller, and `word_starts` takes whole blocks only, so the helpers do that part.
- Copies of a function that the original keeps for inlining (`*_cold`) are one function here.
- Left out of ported tests: the Windows default of `encoding_for_os`, the reuse of one stripe buffer (each stripe has
  its own), and `encode_width_bits` (a constant array here).
- Blood replaces the standard streams inside its process. `tests/bwc_exec.rs` runs the program with real ones: a
  closed pipe, a directory as input, and `/dev/full`, which only Linux has.
- As in Blood, the tests about pseudo files and names that are not UTF-8 do something on Linux only.

## Verification

- Conformance: `heme-conformance hwc`, including the locale cases of bconform's `bwc.json`. Closed stdout,
  `/dev/full`, early close and stdin offsets are in `crates/heme-wc/tests/process.rs`.
- A unit test compares the vector paths with a scalar reference over random valid and invalid input at
  several chunk sizes.
- 1,500 random runs (arguments, locale and content) gave the same output as `bwc`.
- Not checked: Linux execution, including glibc's 5- and 6-byte sequences.
