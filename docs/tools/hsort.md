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

- `key.rs`: field extraction, the exact comparators, and one 64-bit prefix per ordering mode. Different
  prefixes prove the order. A property test checks that they never contradict the comparator.
- `sort.rs`: SIMD record scan (NEON or SSE2), parallel stable radix partition (`rayon`), then a stable sort by
  prefix. Ties load the next eight bytes, the next key, or the whole record, skipping any longer shared prefix
  at once. Input that is already in order, or exactly backwards, is detected in every mode.
- `external.rs`: runs and `-m` share a loser tree with one window per input. The budget formulas are upstream's.
- `general.rs`: exact integer arithmetic; `num-bigint` only for long mantissas and large exponents.
- Records of 512 KiB or more are written straight from the input instead of being copied.
- `sys.rs`: a loader-time constructor reads the inherited `SIGPIPE` disposition and closed descriptors, which
  Rust's runtime changes before `main`.

## Behavior worth knowing (same as bsort)

- Not supported, and refused: `--debug`, `--compress-program`, `--random-source`, `--files0-from`, `+POS` keys.
- `-c` prints the diagnostic with `-` as the name of standard input. `--sort=WORD` errors exit with 1, not 2.
- `-R` uses a new seed for each run.
- An unusable `-T` is only noticed when the sort spills.

## Differences

- A signal ends hsort immediately while it waits for input. bsort notices it only after the next read.
- Temporary files have other names, which shows in the message about a file that cannot be created.

## Verification

- Conformance: `heme-conformance hsort`. bconform has no suite for bsort.
- `tests/cli.rs`: stability, equal results for threads, spilling and mapping, `-R`, signals, `SIGPIPE`,
  descriptor limits, temporary cleanup, `-o` over an input, huge records.
- Random comparison with bsort (files, stdin, keys, `-S`, `-m`, `-c`): 14,500 small and 600 large runs
  without a difference. Inputs above the 512 MiB window were compared by hand.
- Miri passes on the SIMD, partition and gather code.
- Performance is provisional: measured under heavy load, hsort used about 1.0 to 1.6 times the CPU time of
  bsort, was slower in wall time with several threads, and faster when spilling with a small `-S`.
- Not checked: execution on Linux (it compiles for x86-64).
