# hbench

Port of Blood's `bbench` (`apps/bbench`, plus the parts of `pkg/binfmt`, `std/perf` and `std/cli` it uses). Crate: `crates/heme-bench`.

## What it does

Runs one or more commands repeatedly and compares them.

1. Validates the command line, `--cwd`, `--stdin`, the `--compare` report and `--ingest-jsonl` input before launching anything.
2. Optionally takes the epoch lock (`--lock`) and checks the host load (`--max-load`).
3. Resolves each program once, inspects its binary (ELF64, Mach-O 64, PE32+, `#!`), and optionally counts AVX registers with `objdump` (`--check-isa`, `--forbid-avx512`).
4. Runs each command once, hashes its stdout (BLAKE3 or SHA-256, optionally with sorted lines), and disqualifies candidates whose output or exit code differs from the first command.
5. Warms up, then runs timed rounds in ABBA, balanced, sequential or seeded random order, for a fixed count or a time budget.
6. Prints a table and summary; writes JSON (`bbench.v1`) and Markdown on request.

## Algorithms

| Part | Method | Module |
|---|---|---|
| Paired verdict | median of baseline/candidate ratios, 2,000-resample bootstrap with a fixed SplitMix64 seed, gates for IQR, MAD, bimodality, and a 2% minimum effect | `judge.rs` |
| Welch's t-test | exact two-sided Student-t p-value through the incomplete beta function | `welch.rs` |
| `--compare` | matches rows by label then position, Welch p-value, bootstrap of the unpaired median ratio | `compare.rs` |
| Bootstrap medians | rank scan over draw counts, so a resample needs no sort | `judge.rs` |
| Schedules | built up front for fixed counts, per round under a time budget | `schedule.rs` |
| Lock | numbered lock files, taken by hard-linking a complete claim file; stale after 10 minutes | `lock.rs` |

Commands run one at a time by design. Memory is proportional to the number of samples; `--verify-sort` also holds one command's whole stdout.

## OS-specific parts

- `wait4` reports CPU time, page faults, context switches and peak RSS for exactly one child.
- Linux folds the parent's own RSS into a child's `ru_maxrss`. When a child reads at or below our own peak, one extra untimed run under `ptrace` measures it from `/proc/<pid>/status`. Without permission the row shows `<= floor`.
- Linux only: `--hw` (inherited `perf_event_open` counters), `--pin`, `DT_NEEDED` scanning through `ldd`, steal time, CPU governor, SMT and THP facts.
- Timing uses `CLOCK_UPTIME_RAW` on macOS and `CLOCK_MONOTONIC` on Linux.

## Not ported

- Windows (`exec_win.blood`). The PE32+ parser is ported because `--bin` can point at any file.
- The writers, code signing, DWARF and disassembly parts of `pkg/binfmt`, which `bbench` does not call.

## Differences from Blood

- The JSON `version` field says `hbench`. The schema name (`bbench.v1`) and the default lock directory (`bbench-epoch-lock`) are unchanged, so reports and locks work across both tools.
- Children start with the default `SIGPIPE` action. Blood leaves it ignored.
- p-values can differ after about the 12th significant digit, because `ln` and `exp` come from the platform's math library.
- `--ingest-jsonl` rejects a lone surrogate escape (`"\ud800"`). Blood replaces it with U+FFFD.
- Creating a lock directory below a non-directory reports `Not a directory`; Blood says `File exists`.
- With both standard input and standard output closed, a command that reads its input fails under Blood, because its descriptors collide. It runs normally here.
- `--env` with a duplicate key inherited from the parent keeps one value.

## Verification

- Conformance: 135 cases, all matching. Successful runs are fed recorded samples, so tables, verdicts and p-values are compared exactly.
- Random comparison with Blood: 2,000 generated `--ingest-jsonl` runs gave the same table, JSON and Markdown, with p-values compared to 12 significant digits. Live runs gave the same JSON structure, non-numeric values and exit codes.
- Unit tests check the statistics against textbook values, closed forms of the t distribution and boundary cases. Corrupted ELF, Mach-O and PE images are parsed without panicking.
- Not verified at run time: the Linux-only code (`--hw`, `--pin`, the `ptrace` probe, `ldd`). It passes `cargo clippy` for `x86_64-unknown-linux-gnu`, and the text parsers have unit tests.

## Benchmark

Provisional: median of 6 runs and peak RSS on macOS ARM64, with a 1-minute load average above 200 from other work. Do not publish these.

| Workload | Blood | Heme |
|---|---|---|
| analyze-16000-samples | 383 ms / 18 MiB | 270 ms / 13 MiB |
| launch-200-times | 1179 ms / 3 MiB | 1291 ms / 3 MiB |
