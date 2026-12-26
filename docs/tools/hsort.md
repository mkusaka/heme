# hsort

Port of Blood `bsort` 0.1.1 (`apps/bsort`): GNU-style `sort` with `LC_ALL=C` semantics.

## How bsort works

- Each record becomes a 16-byte entry: a 64-bit order-preserving prefix of the first key, a 32-bit offset and a
  length. Entries are partitioned by the first differing bits and refined where prefixes tie.
- A single file of 1 MiB or more is mapped. Other input is read into a window of at most 512 MiB, bytes and
  index together. What does not fit is spilled as sorted runs to `-T` and merged by a tournament.
- `-S` charges GNU's larger per-line allowance, which decides when a sort starts to spill.
- At most 8 threads by default, at most 32 with `--parallel`.
- `-g` rounds like an x87 `long double`, because it targets GNU sort on x86-64 Linux.

## How hsort works

The same way. hsort is a file-by-file port of bsort's algorithms, not only of its output:

- `radix/index.rs`: one SIMD pass finds the records and packs their first words. Line counts are
  estimated from four samples unless a budget needs them exactly.
- `radix/check.rs`: input in plain byte order, or exactly backwards, is detected before anything is indexed.
- `radix/msd.rs`: stripes exchange buckets, a bucket with more than 3/8 of the rows is split again, and each
  bucket is finished by an MSD radix sort with 4, 6, 8, 11 or 15 bits per pass and sorting networks at the end.
  Without a stable order to keep, the first partition works in place and needs no scratch memory.
- `radix/{refine,ties,repack}.rs`: ties load the next word, the next key, or the whole record. Small groups are
  batched so that their cache misses overlap. A 16 or 24 byte prefix shared by all records is skipped at once.
- `engine.rs`: output is gathered in tiles of 512 KiB per worker. Records of up to 8 bytes are written from
  their words, without reading the input again.
- `external.rs`: runs, `-m`, budgets and fan-in as upstream.
- `sys.rs`: a loader-time constructor reads the inherited `SIGPIPE` disposition and closed descriptors, which
  Rust's runtime changes before `main`.

## Port map

| Blood file | hsort file | State | Notes |
| --- | --- | --- | --- |
| `cli.blood`, `types.blood` | `cli.rs` | same | Windows rules for arguments are left out |
| `main.blood` | `main.rs`, `sys.rs` | same | |
| `io.blood` | `io.rs`, `stdio.rs` | same | `-o` is not preallocated, a hint for ext4 without visible effect |
| `key.blood` | `key.rs`, `simd.rs` | same | On [`heme-simd`](heme-simd.md) |
| `compare.blood` | `compare.rs` | same | |
| `general.blood` | `general.rs`, `pow5.rs` | replaced in part | `num-bigint` for `std.bigint`; 128-bit division replaces the bit-by-bit loop for short ratios |
| `engine.blood` | `engine.rs` | same | `pool.rs` for `std.tasks`: workers and the caller share a counter of slots, and idle threads sleep at once |
| `external.blood` | `external.rs` | replaced in part | one loser tree with cached words serves every mode; upstream has one for plain bytes and a winner tree for the rest. It uses 0.85 times the CPU of bsort when spilling |
| `radix.blood` | `radix/mod.rs` | same | |
| `radix/index.blood`, `index_fields.blood` | `radix/index.rs` | same | one generic loop for all kinds of keys |
| `radix/keys.blood` | `radix/keys.rs` | same | |
| `radix/version.blood` | `radix/version.rs` | same | |
| `radix/check.blood` | `radix/check.rs` | same | |
| `radix/msd.blood` | `radix/msd.rs` | same | no variants with 64-bit histograms: an index has fewer than 2^32 rows. Splitting a heavy bucket saves a copy, and freed index buffers are reused as scratch |
| `radix/repack.blood` | `radix/repack.rs`, `refine.rs` | same | three order checks for tied fields are one |
| `radix/refine.blood` | `radix/refine.rs`, `repack.rs` | same | |
| `radix/ties.blood` | `radix/ties.rs` | same | |

## Test map

| Blood file | Tests | hsort file | Ported |
| --- | --- | --- | --- |
| `bsort_tests.blood` | 41 | `src/tests/{cli,compare,radix,exec,seeded}.rs` | 41 |
| `cli_path_fidelity_tests.blood` | 2 | `src/tests/path_fidelity.rs` | 2 |

Every test has its counterpart, but some assertions inside them have none:

- Calls of internal functions with offsets outside of the data, malformed bucket boundaries, dirty histograms or
  field number 0. Upstream returns a neutral value there. Here the slice types and the callers rule them out.
- Windows argument rules, and the comparison of upstream's in-memory file system with the real one.
- Single words that only upstream has as functions: the exact word of `rdx_pack_month_tie` for made-up
  arguments, and the sink's preallocation.
- The seeded tests use another random generator, so their inputs have the same shapes but other values.
- `mapped passthrough` uses files above the 1 MiB from which hsort maps. The order of steps is upstream's.

`tests/cli.rs` adds tests of the real process, and the modules have property tests of their own.

## Behavior worth knowing (same as bsort)

- Not supported, and refused: `--debug`, `--compress-program`, `--random-source`, `--files0-from`, `+POS` keys.
- `-c` prints the diagnostic with `-` as the name of standard input. `--sort=WORD` errors exit with 1, not 2.
- `-R` uses a new seed for each run.
- An unusable `-T` is only noticed when the sort spills.

## Differences

- A signal ends hsort immediately while it waits for input. bsort notices it only after the next read.
- Temporary files have other names, which shows in the message about a file that cannot be created.

## Verification

- Conformance: `heme-conformance hsort`, 330 cases, also with `--live`. bconform has no suite for bsort.
- The ported tests above. `tests/cli.rs`: stability, equal results for threads, spilling and mapping, `-R`,
  signals, `SIGPIPE`, descriptor limits, temporary cleanup, `-o` over an input, huge records.
- Random comparison with bsort (files, stdin, keys, `-S`, `-m`, `-c`): 9,000 small and 300 large runs of the final
  version without a difference.
- Miri passes on the SIMD, partition and gather code.
- Not checked: execution on Linux (it compiles for x86-64).

## Performance

Provisional: Apple silicon, under heavy load, so CPU time and memory count more than wall time. `benchmarks/run.py`:

| Workload | CPU, bsort | CPU, hsort | Memory, bsort | Memory, hsort |
| --- | --- | --- | --- | --- |
| log-lines | 44.7 ms | 43.3 ms | 48 MiB | 48 MiB |
| numeric-one-thread | 54.2 ms | 54.9 ms | 51 MiB | 51 MiB |
| two-csv-keys | 61.8 ms | 60.6 ms | 64 MiB | 62 MiB |
| spill-with-8m-buffer | 102.0 ms | 86.3 ms | 8 MiB | 8 MiB |

- Other modes use 0.6 to 1.07 times the CPU cycles of bsort. `-V` and `-g` on whole records are the slowest.
- `rayon` ran the threads before. Its idle threads yield the processor 33 times before they sleep, which took up to
  1.7 times the wall time of bsort on a busy machine at equal CPU time. With `pool.rs` the medians are 0.8 to 1.1 times
  those of bsort. Not measured on an idle machine yet.
