# hbench

Port of Blood's `bbench`, translated from its source by `blood2rs`, at the pinned commit.

- `crates/heme-bench` is `apps/bbench`.
- `heme-binfmt` is `pkg/binfmt`: the readers and writers of ELF, Mach-O and PE files.
- `std/perf`, `std/hash`, `std/crypto` and `std/json` are in `heme-rt`, `std/cli` in `heme-cli`.

## What it does

Runs one or more commands repeatedly and compares them.

1. Validates the command line, `--cwd`, `--stdin`, the `--compare` report and `--ingest-jsonl` input before launching anything.
2. Optionally takes the epoch lock (`--lock`) and checks the host load (`--max-load`).
3. Resolves each program once, inspects its binary (ELF64, Mach-O 64, PE32+, `#!`), and optionally counts AVX registers with `objdump` (`--check-isa`, `--forbid-avx512`).
4. Runs each command once, hashes its stdout (BLAKE3 or SHA-256, optionally with sorted lines), and disqualifies candidates whose output or exit code differs from the first command.
5. Warms up, then runs timed rounds in ABBA, balanced, sequential or seeded random order, for a fixed count or a time budget.
6. Prints a table and summary; writes JSON (`bbench.v1`) and Markdown on request.

Commands run one at a time by design. Memory is proportional to the number of samples; `--verify-sort` also holds one command's whole stdout.

## OS-specific parts

- `wait4` reports CPU time, page faults, context switches and peak RSS for exactly one child.
- Linux folds the parent's own RSS into a child's `ru_maxrss`. When a child reads at or below our own peak, one extra untimed run under `ptrace` measures it from `/proc/<pid>/status`. When that probe fails and the median cannot be measured, the row shows `<= floor` (zero in JSON, with `peak_rss_floor_bytes` recording the bound). If tracing fails before exec, prepare and cleanup can still run without a payload. This matches Blood's prepared-attempt cleanup contract; the extra hooks are not timed and may have side effects.
- Linux only: `--hw` (inherited `perf_event_open` counters), `--pin`, `DT_NEEDED` scanning through `ldd`, steal time, CPU governor, SMT and THP facts.
- On Unix, the scoped `SIGPIPE` guard and active signal watchers are accounted for at spawn and in the Linux RSS probe. The child drops dispositions and blocks owned by the tool but keeps an inherited `SIG_IGN`.

## File map

Every file of Blood is one file here, with the same functions in the same order. Files are under `src`.

| Blood | Heme |
|---|---|
| `apps/bbench/{main,cli_args,types,suite,schedule,parity,stats,welch,baseline,report,binary}.blood` | the same names with `.rs` |
| `apps/bbench/suite/{probe_isa,report_ingest}.blood` | `suite/` |
| `apps/bbench/binary/{isa,ldd,shell}.blood` | `binary/` |
| `apps/bbench/exec_unix.blood` | `exec_unix.rs` |
| `apps/bbench/exec_win.blood` | `exec_win.rs`. Its pure functions run and are tested on every system; the calls into Windows are not available |
| what Blood's derivers write for `types`, `baseline` and `cli_args` | `expanded/` |
| `pkg/binfmt/{endian,elf64,macho64,pe,codesign,patch,dwarf_line,x86_isa_scan}.blood` | `heme-binfmt`, the same names |

## Hand edits

Written by hand:

| File | Why |
|---|---|
| `src/bench_wait_sys.rs` | The Linux functions of `extern service BenchWaitSys` (`fork`, `dup2`, `chdir`, `getpid`, `execvpe`, `ptrace`, and the system call for `--pin`). Blood declares them for its own linker; here they call `libc` with the same names, parameters and answers |
| `src/rational.rs` | The positive decimal subset of `pkg/rational` needed by `baseline.blood` (see below) |

`exec_unix.rs` uses `unsafe` around operations on initialized spawn actions and attributes. The two signal attribute setters call the same libc functions as `heme-rt` because its raw wrappers are private. Some Linux calls use the local `bench_wait_sys` path. The test patch removes an unnecessary `mut` and prints a skip reason when Linux denies ptrace: Rust's test runner counts this as a pass rather than a runtime skip. The subprocess RSS test checks measured samples, their summary and the documented Linux upper-bound branch instead of requiring a measurement when tracing is unavailable. The handwritten hook test checks the full launch sequence and ties the optional probe's hooks to the actual RSS report.

### Exact regression threshold (Blood v0.0.28)

`baseline.rs` keeps Blood's finite-value checks, fast exits, shortest compact decimal formatter and fallback to `delta_pct > pct`. The patch connects the unsupported `rational.Rational.parse` call to the local implementation. The eight generator diagnostics in `messages.txt` concern this missing package and its methods; the generated arithmetic expression itself is unchanged.

The gate compares `current * 100 > baseline * (100 + pct)` using exact fractions, not the rounded percentage. Small values use reduced unsigned 64-bit fractions, cross-cancellation before multiplication and 128-bit cross products. Overflow or a large decimal exponent promotes to Blood's `BigInt` in `heme-rt`, without a new dependency. Unlike the general package, this subset does not parse arbitrary fractions, handle signed arithmetic, or cross-cancel and reduce large fractions. This can change allocation and promotion, not the comparison for positive finite shortest decimals. The standalone `pkg/rational` API and its tests are outside this port.

One element is copied where Blood only looks at it: a row in `baseline.blood`.

## Test map

All 74 `bbench` tests are translated. The binary format tests live in the separate `heme-binfmt` crate.

| Blood | Tests | Heme |
|---|---:|---|
| `apps/bbench/bbench_tests.blood` | 74 | `src/tests/bbench.rs` |
| `pkg/binfmt/binfmt_tests.blood` | 101 | `heme-binfmt`, `src/tests/binfmt.rs` |
| `pkg/binfmt/binfmt_audit_tests.blood` | 28 | `src/tests/binfmt_audit.rs` |
| `pkg/binfmt/dwarf_line_tests.blood` | 16 | `src/tests/dwarf_line.rs` |
| `pkg/binfmt/patch_tests.blood` | 14 | `src/tests/patch.rs` |
| `pkg/binfmt/patch_miss_tests.blood` | 11 | `src/tests/patch_miss.rs` |
| `pkg/binfmt/pe_rva_tests.blood` | 6 | `src/tests/pe_rva.rs` |
| `pkg/binfmt/elf64_tests.blood` | 11 | `src/tests/elf64.rs` |
| `pkg/binfmt/x86_isa_scan_tests.blood` | 4 | `src/tests/x86_isa_scan.rs` |

## Differences from Blood

The name in messages, help and the JSON `version` field is `hbench`. The schema name (`bbench.v1`) and the default lock directory (`bbench-epoch-lock`) are unchanged, so reports and locks work across both tools. The owner written into a lock file, and shown when the lock is held, is `bbench-PID` as well.

On macOS, with both standard input and standard output closed at startup, a command that reads a file given with `--stdin` fails under Blood (`bbench --stdin f 'grep -c x' <&- >&-`: exit 1), because the pipe for its output takes the number of its input. It runs normally here, and then only the table cannot be printed (exit 2). In 56 runs with every combination of closed streams these 6 differ, and on Linux none. See "Closed standard streams" in [heme-rt](heme-rt.md).

No other difference is known.

### Changes from the port by hand

The version before this one was written by hand and differed from Blood in two more places. Both now behave as in Blood:

- The owner in a lock file, and in the message when the lock is held, is `bbench-PID`. It was `hbench-PID`. The test `a_held_lock_refuses_a_second_run` expects the new text.
- Creating a lock directory below a file reports `File exists`. It was `Not a directory`.

## Verification

For v0.0.28 on macOS ARM64, `cargo test -p heme-bench -- --test-threads=1` passed 74 translated tests and 19 CLI tests. The regression gate test covers 34 threshold cases plus wide and non-finite inputs. The Linux-only probe path was not exercised. `edits.py check hbench` reported zero differing lines across 22 generated files.

### Linux RSS and hook verification (2026-12-31)

On Linux x86-64 (kernel 6.18.64, glibc 2.41; Blood v0.0.28, Rust 1.90.0), the original port's subprocess RSS and hook tests failed in a sandbox that denies tracing. The unmodified Heme and Blood programs followed the same fallback contract. A standalone controlled child experiment measured post-exec `VmHWM` of 4,608 KiB for a 4 MiB allocation after release, but `wait4` reported 25,088 KiB when the parent's retained allocation was 24 MiB. A 40 MiB child's measured peak was 41,472 KiB by both measurements. Tracing the experiment's own disposable child returned EPERM; no policy or permission was changed.

The actual pinned `bbench` and `hbench` were run with the same single-command payload, one parity check, one warmup and two timed runs. Prepare wrote `px`, the payload wrote `r`, and cleanup wrote `c`.

| Payload allocation | Blood and Heme RSS | Hook sequence (both) |
|---|---|---|
| 0 MiB | `floored`, median 0 (unmeasured), 0 observations, valid positive bounds | `pxrc` × 4 + `pxc` |
| 32 MiB, pages touched | `wait4`, 33,947,648 bytes, 2 observations | `pxrc` × 4 |

Both exited successfully and verified the same 12-byte stdout digest. The floors of the two benchmark processes were different as expected; they are not the measured memory of the payload.

The fix changes only the tests and the generated-test patch: the telemetry test checks sample extrema, median, observation count, method, floor, notice and its rendered value; the hook test requires every normal invocation and only accepts an incomplete extra probe when the same report proves the documented unmeasured state. Zero is not accepted as an actual measurement. A partially measured row can legitimately have median zero (e.g. two timed samples, one unavailable), method `wait4` and an observation count matching the positive samples.

`cargo test --locked --no-fail-fast -p heme-bench -- --test-threads=1`: 91/93 on the original, 93/93 after both test corrections (74 library, 19 CLI). The existing ptrace-only test returns after recording denial, which Rust counts as a pass; the successful tracing branch was not exercised in this sandbox. No production code, measurement policy, test enablement, or Blood behavior was changed. `edits.py check hbench` reported zero differing lines across the 22 generated files. This is a measurement and test-contract finding, not a claim that memory usage or runtime improved.

### Earlier release verification

The following measurements and comparisons predate the v0.0.28 update:

| Compared | Linux x86-64 | Linux ARM64 | macOS ARM64 | Differences |
|---|---:|---:|---:|---|
| Tests of Blood | 245 | 245 | 245 | |
| Conformance cases, live | 135 | 135 | 135 | none |
| Further command lines and reports, including the widths of Unicode names | 215 | 215 | 215 | none |
| Random `--ingest-jsonl` runs: table, JSON, Markdown, errors | 5,000 | 5,000 | 1,500 | none |
| Damaged ELF, Mach-O and PE images given to `--bin`, with the JSON report | 16,000 | 8,000 | 3,000 | none |
| Runs that launch commands: exit codes and output with the measured numbers masked | 9 | 9 | 9 | none |

On Linux the tests of Blood include the run under `ptrace` that measures the memory of a child. The tests of the port by hand, `tests/cli.rs`, pass as well.

Not verified: `--hw`, whose counters need a machine that allows them.

## Benchmark (before v0.0.28)

Over 215 cases on macOS ARM64, relative to Blood (minimum of 7 runs, geometric mean): instructions 0.73, at most 0.97; peak RSS 0.96. Three small cases took 2 to 3 MiB more in this series and other ones in earlier series; repeated 11 times, they need at most 1.05 times the memory of Blood.

The peak memory of `--ingest-jsonl` with 16,000 samples changes from run to run in both programs: 16 to 21 MiB in Blood and 16 to 23 in Heme, 40 runs in turns on a busy Mac. The medians were 1.12 times apart there, and between 1.10 and 1.23 in the benchmarks. On Linux Heme needs less than Blood. The reason for the spread is not known.

CPU time was not measured on a quiet machine.
