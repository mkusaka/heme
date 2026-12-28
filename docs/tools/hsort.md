# hsort

Port of `bsort` 0.1.1 (`apps/bsort`) at the pinned commit, translated by `blood2rs`: GNU-style `sort` with `LC_ALL=C` semantics.
The reference is Blood v0.0.25. Only `Cargo.toml`, the head of `src/root.rs`, `src/bin.rs`, and the places in `scripts/blood2rs/edits/hsort.patch` are written by hand. Each file of
Blood is the Rust file of the same name.

## Blood's design

- Each record becomes a 16-byte entry: a 64-bit order-preserving prefix of the first key, a 32-bit offset and a
  length. Entries are partitioned by the first differing bits and refined where prefixes tie.
- `radix/index.blood`: one SIMD pass finds the records and packs their first words. Line counts are estimated from
  samples unless a budget needs them exactly.
- `radix/check.blood`: input in plain byte order, or exactly backwards, is detected before anything is indexed.
- `radix/msd.blood`: stripes exchange buckets, and each bucket is finished by an MSD radix sort with sorting networks at the end.
- `radix/{refine,ties,repack}.blood`: ties load the next word, the next key, or the whole record.
- A single file of 1 MiB or more is mapped. Other input is read into a window of at most 512 MiB, bytes and
  index together. What does not fit is spilled as sorted runs to `-T` and merged by a tournament.
- `-S` charges GNU's larger per-line allowance, which decides when a sort starts to spill.
- At most 8 threads by default, at most 32 with `--parallel`.
- `-g` rounds like an x87 `long double`, because it targets GNU sort on x86-64 Linux.

## Behaviour kept from Blood

- Not supported, and refused: `--debug`, `--compress-program`, `--random-source`, `--files0-from`, `+POS` keys.
- `-c` prints the diagnostic with `-` as the name of standard input. `--sort=WORD` errors exit with 1, not 2.
- `-R` uses a new seed for each run.
- An unusable `-T` is only noticed when the sort spills.
- A signal that arrives while the program waits for input is noticed after the next read.
- `SIGHUP`, `SIGINT` and `SIGTERM` end the program also when its parent had them ignored, as `nohup` does. The exit status is then
  128 plus the number of the signal, and there is no output.

## Differences

- The program calls itself `hsort`, and `--version` prints the version of the package. The pinned bsort says `bsort 0.1.1`.
- `std.slice.sort_unstable_by` of Blood is `sort_unstable_by` of Rust (5 calls: 4 in `radix/refine.rs`, 1 in `radix/ties.rs`). The order of
  equal items may differ and cannot be seen. One call compares the offset of the line last, so no two items are equal. The others
  compare the offset last with `-s` or `-u`, and otherwise the bytes of the whole line, so only identical lines are equal.
  What it costs is under Performance.
- Closed standard streams: see "Closed standard streams" in `heme-rt.md`.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bsort_tests.blood` | `src/tests/bsort.rs` | 44 |
| `cli_path_fidelity_tests.blood` | `src/tests/cli_path_fidelity.rs` | 2 |

46 upstream tests, 1 without a Rust test ("small files, empty inputs, and short stdin defer Tasks.width until the parallel threshold": it puts a layer in place of `Tasks`, which has no place for one here), 0 Rust tests without an upstream test.

## Checks

| Check | Where | Result |
| --- | --- | --- |
| Upstream tests | Linux x86-64 and ARM64, macOS ARM64 | all pass |
| `tests/cli.rs` of the first port: 13 tests of signals, closed pipes, limits, temporary files, `-o` over an input | the same three | all pass; two were changed to what bsort does with signals |
| `conformance/cases/hsort.toml` with `bsort` run beside it | the same three | 330 of 330 |
| Random files, options and keys against `bsort` | the same three | 600 runs in all, 0 differences |
| Numbers at the edges (`-n`, `-g`, `-h`, with `-r`, `-s`, `-u`) against `bsort` | the same three | 10,200 runs in all, together with `hcsv`, 0 differences |
| Combinations of options and inputs of the measurement below | macOS ARM64 | 449, 0 differences in the output |
| What the translator reads and does not use (`reads.py`) | | nothing without a reason |

Not done: the comparison of the intermediate code of both compilers, which `hsed` has. The parallel parts run on the
hand-written runtime of `heme-rt`, not on a translation of Blood's.

## Performance

449 combinations of options and inputs against `bsort` on a loaded Apple M-series Mac, with the
release profile of this repository. Every output was the same. Times are left out, because the load changes them.

| `hsort` / `bsort` | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.93 | 0.94 | 1.05 |
| Peak memory | 0.95 | 0.96 | 1.11 |

No combination needs more than 1.10 times the instructions. With the sort of the standard library of Rust, which the first translations called, lines in reversed
order did (the least of 5 runs):

| Lines in reversed order | Instructions with Rust's sort | Instructions with Blood's sort |
| --- | --- | --- |
| `-i` | 1.140 | 0.935 |
| `-d -f -b` | 1.085 | 0.868 |
| `-d` | 1.029 | 0.828 |

With `-i`, Rust's sort asks for 300,675 comparisons and Blood's for 182,344, and a comparison is slow there.

The sign of a number in `radix/keys.rs` is chosen with `std::hint::select_unpredictable` (`rdx_signed`, by hand). As the `if` of the source it was a branch, where `bsort` has a conditional move.
Time against `bsort` built for the same processors (`x86-64-v3`), medians of 25 to 30 runs in turns on machines of GitHub, before and after:

| Input, `--parallel=1` | EPYC 9V45 | Xeon Platinum 8573C | Xeon Platinum 8370C | Neoverse-V3 |
| --- | --- | --- | --- | --- |
| `-n`, 2 million integers of either sign | 1.09 → 1.00 | 1.15 → 1.02 | 1.08 → 1.01 | 1.04 → 0.99 |
| `-n`, with 3 decimals | 1.11 → 1.02 | 1.12 → 1.01 | 1.07 → 1.01 | 1.03 → 1.00 |
| `-t, -k2,2n` | 1.08 → 0.99 | 1.13 → 1.01 | 1.07 → 1.02 | 1.09 → 0.99 |
| `-n`, positive integers | 1.01 → 1.02 | 1.02 → 1.03 | 1.00 → 1.02 | 0.99 → 1.00 |

`-c` costs more than in `bsort` only in the start of the program: each symbol imported from libc costs about 50,000 instructions.

The first port is at the tag `before-conversion`.
