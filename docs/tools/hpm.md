# hpm

Port of `bpm` 0.1.3 (`apps/bpm`) at the pinned commit, translated by `blood2rs`. Each file of Blood is the Rust file of the same name.
The terminal is in [heme-terminal](heme-terminal.md), the views in [heme-tui](heme-tui.md), the options in [heme-cli](heme-cli.md).
The first port, written by hand, is at the tag `before-conversion`.

## Blood's design

- Lists processes to sort (`cpu`, `mem`, `pid`, `name`, `start`), filter, show as a tree, inspect, and signal. Without a terminal, or with `--once` or `--json`,
  it prints one snapshot.
- CPU use is measured between two readings, 200 ms apart for a snapshot, as a share of one core.
- macOS: `proc_listallpids`, then one `sysctl(KERN_PROC_PID)` and `proc_pidinfo` for each process. User names come from `dscl`. Linux: `/proc` and `/etc/passwd`.
- Control characters, bidirectional overrides and line separators are escaped in every output, because processes choose their own names.
- A signal is sent only if the pid still belongs to the process that was selected. The start time is read again just before sending. pid 0 and pids that do not
  fit are refused, because `kill` would take them for groups.

On macOS, other users' processes have no CPU, memory, threads, or arguments unless hpm runs as root.

## Written by hand

`blood2rs` writes everything in `src` except `lib.rs`, `bin.rs`, and these places:

| Place | What | Reason |
| --- | --- | --- |
| `csys.rs` | the system calls that `procs/darwin.blood` declares | They take and fill memory, so each has its `unsafe` and the reason why it holds. |
| `procs/windows.rs` | Local FILETIME conversion and Rust's lossy UTF-16 decoder | The runtime exposes the former only in its tests and lacks the latter. UTF-16 fast-path parity has not been measured. |
| `tui.rs`, one comparison | `*k == "K"` for `k == "K"` | The row of the table is lent. |

## Differences

- The program calls itself `hpm`.
- Windows is not supported. The v0.0.28 pure Windows decoders and tests are translated. Staging leaves the Windows-only extern service empty; the live backend test returns early on non-Windows systems. `ColorDepth` comes from `heme-terminal`.

## Limitation taken over from Blood

A terminal is not restored when hpm on macOS was started by a program that handles signals with `SA_SIGINFO`, and ends by such a signal. `reset` repairs the
terminal. See "a terminal that is not restored" in [hdu](hdu.md), with the cause and the steps to reproduce it.

## Changes from the first port

- A terminal is no longer restored in the case above.
- The process table is read as Blood reads it, with one call for each process, and user names come from `dscl`. The first port asked for the whole table at once and used
  `getpwuid_r`. A snapshot took about 0.01 s of system time then and takes 0.04 to 0.05 s now, as in Blood (macOS ARM64, 3 runs each, loaded Mac).
  Both are candidates for improvement after the translation.
- The completion scripts are those of Blood. `rewrites` for hpm in `conformance/upstream.toml` is no longer needed.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bpm_tests.blood` | `tests/bpm.rs` | 58 |
| `procs_tests.blood` | `tests/procs.rs` | 43 |

101 upstream tests, 0 without a Rust test.

## Checks

- `conformance/cases/hpm.toml` against Blood run beside it: 44 of 44 on Linux x86-64, 44 of 44 on Linux ARM64, 44 of 44 on macOS ARM64.
- Random processes with hostile names, and options against Blood, with the release build: 750 runs on the three systems, 0 differences.

- `tests/snapshot.rs`: fields, sorting, filtering, trees, hostile names, CPU use, and closed output. With `HEME_BLOOD_BIN`, every stable field of every process is
  compared with Blood.
- `tests/tui.rs`: the list on a pseudo-terminal: filter, details, picker, signals to the test's own children, colours, restoration. With `HEME_BLOOD_BIN`,
  the screen after every key at five sizes, and every byte of a session with an empty list under four kinds of terminal.

How the translation was compared with Blood, on macOS ARM64:

| Crate | Functions, by the code of both compilers | Calls with every argument equal | Functions, by their conditions |
| --- | --- | --- | --- |
| `hpm` | 153, 0 without a partner | 945 of 1211 | 160 |

What differs was read against the source: branches of other systems, library calls that one side puts in place, and other ways to write the same. Of the calls that are not in the
third column, most have one argument or none, or belong to `std`, which has other forms in Rust. Nothing that the converter dropped is without a reason (`reads.py`), and no number got
its type from Rust's default where the result depends on it (`numfb.py`).

## Performance

13 combinations of options and inputs against Blood, five runs each on a loaded Apple M-series Mac (load about 302), with the release profile of this repository.
macOS counts the instructions of the kernel, too, and there are more of them on a busy machine: Blood took 739 million for `--si -j1` of hdu in one series and 1,187 in another.
So the ratios can be compared, and the numbers of two series cannot. Times are not given.

| Heme / Blood | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.99 | 0.99 | 1.01 |
| Peak memory | 0.92 | 0.93 | 0.94 |

| Case | Instructions, Blood / Heme (millions) | Peak memory, Blood / Heme (MiB) |
| --- | --- | --- |
| `once` | 170 / 168 | 5.0 / 4.7 |
| `json` | 181 / 173 | 5.3 / 5.0 |
| `tree` | 170 / 170 | 5.2 / 4.9 |
| `filter` | 168 / 165 | 4.9 / 4.4 |
| `help` | 18 / 18 | 2.5 / 2.1 |

## Not verified

- Running as root.
