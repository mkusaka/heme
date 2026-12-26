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

- Children start through `posix_spawnp` without spawn attributes. The child opens its own standard streams and enters its own directory, everything else is prepared before the clock starts, and it inherits our signal state. As in Blood, `SIGPIPE` is therefore ignored in children.
- `wait4` reports CPU time, page faults, context switches and peak RSS for exactly one child.
- Linux folds the parent's own RSS into a child's `ru_maxrss`. When a child reads at or below our own peak, one extra untimed run under `ptrace` measures it from `/proc/<pid>/status`. Without permission the row shows `<= floor`.
- Linux only: `--hw` (inherited `perf_event_open` counters), `--pin`, `DT_NEEDED` scanning through `ldd`, steal time, CPU governor, SMT and THP facts.
- Timing uses `CLOCK_UPTIME_RAW` on macOS and `CLOCK_MONOTONIC` on Linux.

## Port map

Blood files are under `apps/bbench` unless noted, Heme files under `crates/heme-bench/src`. "Same" means the same algorithm and data flow; small functions are often merged. "Condensed" means the behavior was compared through tests and output, not function by function.

| Blood | Heme | State | Notes |
|---|---|---|---|
| `main.blood` | `main.rs`, `startup.rs` | same | Descriptors closed at startup are recorded before the Rust runtime reopens them |
| `cli_args.blood` | `cli.rs`, `shell.rs` | condensed | |
| `std/cli` (the parts used) | `opt.rs`, `completions/` | condensed | Parser, help, error blocks, suggestions |
| `types.blood` | `types.rs` | same | JSON goes through `serde_json` instead of Blood's derived codec |
| `suite.blood`, `suite/probe_isa.blood`, `suite/report_ingest.blood` | `suite.rs`, `isa.rs` | same | |
| `exec_unix.blood`: spawn, drain, reap | `exec.rs` | same | |
| `exec_unix.blood`: host facts, pinning, ptrace probe | `host.rs` | same | |
| `exec_win.blood` | none | missing | Windows only |
| `parity.blood` | `parity.rs` | same | Lines are sorted with `sort_unstable` instead of a heap sort of spans: 0.3 s instead of 1.8 s CPU for 3 million lines |
| `std/hash.blood` (BLAKE3) | `blake.rs`, `blake3` crate | same / replaced | On ARM64 the 16-chunk, 8-lane kernel is ported, because the crate's four lanes were 10% slower. The crate does the upper tree levels, the tail, and everything on x86-64 |
| `std/crypto` (SHA-256) | `sha2` crate | replaced | Same digest, 1% less CPU than Blood. Version 0.10 has no ARM64 instructions and was five times slower |
| `schedule.blood` | `schedule.rs`, `rng.rs` | same | |
| `stats.blood` | `stats.rs` | same | |
| `welch.blood` | `welch.rs` | same | `ln` and `exp` come from the platform's math library |
| `std/perf/stats.blood` | `judge.rs` | same | Only the default policy |
| `std/perf/epoch_lock.blood` | `lock.rs` | same | |
| `std/perf` (counters) | `hw.rs` | condensed | Linux only |
| `baseline.blood` | `compare.rs`, `ingest.rs` | same | |
| `report.blood` | `report.rs`, `fmt.rs` | condensed | |
| `binary.blood` | `binary.rs`, `inspect.rs` | same | Windows path rules are left out |
| `binary/isa.blood` | `isa.rs` | same | The scanner is the same constant-space state machine |
| `binary/ldd.blood` | `ldd.rs` | condensed | |
| `binary/shell.blood` | `shell.rs` | same | |
| `pkg/binfmt/{endian,elf64,macho64,pe}.blood` | `binfmt/` | same | Only the readers `bbench` calls. Header fields that neither it nor the tests read are not stored |
| `pkg/binfmt`, the rest | none | missing | `bbench` does not call the writers, code signing, DWARF, patching, `ar`, universal binaries, symbol tables or import thunks |

## Test map

Each Blood test is one Rust test with a matching name. `(p)` marks files where some tests keep only the assertions about ported functions.

| Blood | Tests | Heme | Ported | Not ported |
|---|---:|---|---:|---|
| `bbench_tests.blood` (p) | 69 | `src/tests/{stats,render,cli_e2e,ingest,isa}.rs` | 66 | 3 for Windows: usage accounting through job objects, `CommandLineToArgvW` splitting, `.exe` and batch file suffixes |
| `pkg/binfmt/binfmt_tests.blood` (p) | 99 | `src/binfmt/tests.rs` | 24 | 75 for functions that are not ported: byte sink and LEB128, dynamic and glibc tables, notes, `ar`, universal and symbol tables, signing, x86 decoder, string scanner, PE imports and checksum |
| `pkg/binfmt/binfmt_audit_tests.blood` (p) | 24 | `src/binfmt/tests.rs` | 5 | 19, the same functions |
| `pkg/binfmt/elf64_tests.blood` (p) | 6 | `src/binfmt/tests.rs` | 2 | 4 for dynamic and note parsing |
| `pkg/binfmt/{pe_rva,patch,patch_miss,dwarf_line}_tests.blood` | 47 | none | 0 | 47 for the import index, patching and DWARF line tables |
| `std/perf/stats_tests.blood` | 29 | `src/tests/judge.rs` | 18 | 11: 7 vary a policy that `bbench` never changes, 4 test helpers that Heme does not have or Blood's contract traps |

Assertions left out of ported tests: Windows variants of path, environment and quoting helpers; absent file ids, which Unix always has; system call numbers, which `libc` provides; and the default seed and hash names as separate constants.

Two test seams replace Blood's effect handlers: `resolve_exec_with` takes the path resolver, and `Lock` takes the clock.

## Differences from Blood

- The JSON `version` field says `hbench`. The schema name (`bbench.v1`) and the default lock directory (`bbench-epoch-lock`) are unchanged, so reports and locks work across both tools.
- p-values can differ after about the 12th significant digit, because `ln` and `exp` come from the platform's math library.
- Creating a lock directory below a non-directory reports `Not a directory`; Blood says `File exists`.
- With both standard input and standard output closed, a command that reads its input fails under Blood, because its descriptors collide. It runs normally here.

## Verification

- Conformance: 135 cases, all matching. Successful runs are fed recorded samples, so tables, verdicts and p-values are compared exactly.
- Random comparison with Blood: of 3,200 generated `--ingest-jsonl` runs, all but one gave the same table, JSON and Markdown; that one differed in the 12th significant digit of a p-value. Live runs gave the same JSON structure, non-numeric values and exit codes.
- 16,000 damaged ELF, Mach-O and PE images passed to `--bin` gave the same metadata as Blood.
- 204 unit and integration tests, see the test map.
- The Linux code passes `cargo clippy` for `x86_64-unknown-linux-gnu` but was not run while porting it. The end-to-end tests cover the `ptrace` probe and `--pin` when they run on Linux; `--hw` counters need a machine that allows them.

Building needs a C compiler, for the `blake3` crate.

## Benchmark

Provisional: median CPU time (user and system, including the launched commands) and peak RSS of 10 runs on macOS ARM64, with a 1-minute load average above 170 from other work. Do not publish these.

| Workload | Blood | Heme |
|---|---|---|
| analyze-16000-samples | 156 ms / 21 MiB | 111 ms / 14 MiB |
| launch-200-times | 369 ms / 4 MiB | 369 ms / 3 MiB |

Outside the workloads, hashing output during the parity check (BLAKE3, 500 MB, including the command that writes it) took 530 ms of CPU against Blood's 551 ms.
