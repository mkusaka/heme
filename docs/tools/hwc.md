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

- `count.rs`: a word is a run of bytes outside white space, and the lead byte of a white-space scalar
  always starts a fresh sequence. Words therefore need no decoding or validation, only a mask of
  white-space bytes per 64-byte block (`simd.rs`: NEON, SSE2, scalar fallback).
- Characters: `simdutf8` validates 16 KiB spans and sequence starts are counted; an invalid span is
  decoded one scalar at a time.
- A chunk never ends inside a UTF-8 sequence: the unfinished tail moves to the next read.
- Regular files of 8 MiB or more use up to eight threads with `pread`. Cuts are placed after a newline
  within 256 KiB; without one the file is streamed. A size change during the scan also falls back.
- `width_table.rs` was measured from the pinned binary: `bwc -L` was run for every scalar value.
- `main` is the C entry point, because the Rust runtime reopens closed descriptors as `/dev/null` and
  would hide a closed stdout or stdin.

## Differences

- Shell completion functions are called `_hwc_complete`. The runner rewrites the name before comparing.
- On Linux, a regular file with no allocated blocks is read instead of checked with `fstatfs`. Results are
  the same; a fully sparse file takes longer.

Differences from GNU `wc` are the ones bwc has: `-- -` names a file, unassigned scalars have the UAX #11
width, `--files0-from`, `--total` and `--debug` are rejected, and `POSIXLY_CORRECT` is ignored.

## Verification

- Conformance: `heme-conformance hwc`, including the locale cases of bconform's `bwc.json`. Closed stdout,
  `/dev/full`, early close and stdin offsets are in `crates/heme-wc/tests/process.rs`.
- A unit test compares the vector paths with a scalar reference over random valid and invalid input at
  several chunk sizes.
- 1,500 random runs (arguments, locale and content) gave the same output as `bwc`.
- Not checked: Linux execution, including glibc's 5- and 6-byte sequences.
