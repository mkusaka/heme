# heme-compress

Blood's `std.compress`: DEFLATE, gzip, and Zstandard, translated by `blood2rs` with the tests. `hgrep -z` uses the
decoders. The encoders are there for the tests, which build their inputs with them.

In Blood v0.0.28, gzip shares `deflate::Bits` with DEFLATE. Its fast loop carries the next Huffman root lookup across
refills and sees only the current member's history. Zstandard's `compress_options_with_scratch_into` takes per-frame
checksum, content size and window settings. The window limits both block size and match distance.

## Hand edits

| Function | Why |
| --- | --- |
| `gzip/stream.rs` `step_compressed` | The feed and the two tables leave the decoder while the window grows (borrows) |
| `gzip/huffman.rs` `huffman_fill` | The symbols leave the tables while the lookup table is filled (borrows) |
| `zstd/decode/stream.rs` `decoder_try_push_whole` | The tables of the dictionary are borrowed after the last call that changes the decoder |
| `zstd/decode/stream.rs` `decoder_step_block_data` | The block leaves the decoder while the window grows (borrows) |
| `deflate/encode/dispatch.rs` `deflate_planned` | A mutable slice is lent, not moved, inside the loop (borrows) |
| `gzip/stream.rs` `step_compressed_fast` | Blood's compiler drops the bounds checks of the loop. Slices of a known length let Rust drop them |
| `zstd/decode/seq_fast.rs` `run_seqs_fast` | The bounds checks of two loads are the conditions of the loop |
| `zstd/decode/seq_core.rs` `copy_short_match` | One check of 48 bytes at each place instead of one per load and store |

## Replacements

| Blood | Rust | Reason |
| --- | --- | --- |
| `@intrinsic("crc32_ieee_update")`, which the compiler writes | `crc32fast` | There is no source to translate |

The routine in the `bgrep` binary and `crc32fast` 1.5.6 gave the same result for 19,207 combinations of length (0 to 1,199
and up to 16 MiB), alignment, and starting value. Measured on macOS ARM64, `crc32fast` over Blood:

| Bytes | Cycles | Instructions |
| --- | --- | --- |
| 32 | 0.52 | 0.96 |
| 64 | 0.50 | 0.70 |
| 256 | 0.58 | 0.85 |
| 1,024 | 0.85 | 0.97 |
| 4,096 | 0.84 | 1.00 |
| 65,536 | 0.98 | 1.02 |
| 1,048,576 | 0.99 to 1.04 | 1.03 |

At 16 MiB the cycles spread from 0.63 to 1.51 between runs, so they say nothing. The streaming gzip decoder hands over at most about
100 KiB at a time. Below 32 bytes, Blood does not use the intrinsic, and its table code is translated. x86-64 was not measured.

Blood writes `while true`; the lint `while_true` is allowed for that.

## Test map

The names in Blood are those of `std/compress`.

| Upstream | Rust | Tests |
| --- | --- | --- |
| `deflate_tests.blood` | `src/deflate/tests/deflate.rs` | 29 |
| `gzip_tests.blood` | `src/gzip/tests/gzip.rs` | 44 |
| `zstd_tests.blood` | `src/zstd/tests/zstd.rs` | 33 |
| `zstd_options_tests.blood` | `src/zstd/tests/zstd_options.rs` | 3 |
| `zstd_dict_tests.blood` | `src/zstd/tests/zstd_dict.rs` | 45 |
| `zstd_decode_audit_tests.blood` | `src/zstd/tests/zstd_decode_audit.rs` | 6 |

## Checks

Blood v0.0.28: `gen.py` reported zero messages for all three codecs. `edits.py check deflate gzip zstd` found no differences
across 36 generated files. On macOS ARM64, `cargo test -p heme-compress --lib` passed all 160 upstream tests, including
the new gzip member-history test and three Zstandard options tests. `cargo fmt -p heme-compress --check` and
`cargo clippy -p heme-compress --all-targets --no-deps -- -D warnings` passed.

Earlier checks (before the v0.0.28 update):

- Upstream tests: 154 of 154 on macOS ARM64, Linux ARM64 and Linux x86-64. Tests with a seed ran with the eight seeds that Blood uses, and
  the 21 limits on allocations were checked.
- `hgrep -z` with these decoders against `bgrep -z`: 2,000 random gzip and Zstandard files on each of the three, most of them damaged or
  cut, without a difference in the output, the messages, or the exit code.
- Every vector operation that the codecs use gave the same results as Blood on macOS ARM64.
- Clippy without a warning on macOS ARM64 and Linux x86-64.

## Performance

Before the v0.0.28 update, `hgrep -z` against `bgrep -z` on macOS ARM64, median of five runs:

| Input | Instructions | Peak memory |
| --- | --- | --- |
| gzip, 240 MB of text | 1.09 | 0.70 |
| Zstandard, 240 MB of text | 1.06 | 0.80 |
| gzip, 12 MB | 0.97 | 0.70 |
| Zstandard, 12 MB | 0.97 | 0.80 |
| 3,000 small gzip files, `-j1` | 0.95 | 0.76 |
| 3,000 small Zstandard files, `-j1` | 0.96 | 0.73 |
