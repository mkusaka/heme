# hdu

Port of `apps/bdu` 0.1.3. The walk is in [heme-walk](heme-walk.md) and the terminal in
[heme-terminal](heme-terminal.md).

## What it does

- Scans one or more operands and shows disk usage as ranked lists, `--tree`, `--flat`, `--by-ext`,
  `--json`, paths, or GNU `du` lines, or in an interactive browser when run alone on a terminal.
- Imports and exports ncdu JSON v1. Names are raw bytes in both directions.
- Counts each inode once. The bytes of a hard-linked file belong to the lowest directory that
  contains all of its names, and the first name in directory order shows them. `-l` counts every
  name. Several operands share one set of inodes and directories.

## Design

| Part | Blood | Heme |
|---|---|---|
| Listing, macOS | `getattrlistbulk` | same, with a `stat` when an attribute is missing |
| Listing, Linux | `getdents64` + `statx(DONT_SYNC)` | same |
| Parallelism | up to 32 workers with work stealing, after a chain of single directories on one | same |
| Opening | relative to pinned parent descriptors | same |
| Memory | a separate streaming summary for bounded views | one tree for every view. For bounded views, workers count files that cannot be shown without storing them |
| Large flat directory, Linux | several threads `stat` one directory | same |

`-L` uses one worker, as in Blood, because the set of visited targets depends on the order.

The browser scans on its own thread, so it paints before the scan starts and quits within 12 ms
even if a system call hangs. Deleting opens each parent with `O_NOFOLLOW` and never follows a link.
The terminal is restored on exit, on SIGINT, SIGTERM, SIGHUP, and SIGQUIT, and while suspended.

Blood has two code paths for the same report, and they differ slightly. `View::summary` keeps the
differences of its streaming path: entries that could not be statted are not rows, equal files are
ordered by parent directory, and errors name the operand as typed.

## Port map

"Not compared" means that the behaviour is the same, but that the data structures and algorithms have
not been checked against Blood's one by one yet.

| Blood | Heme | State | Note |
|---|---|---|---|
| `main.blood` | `main.rs`, `cli.rs` | not compared | `cli.rs` stands for the part of `pkg/cli` that parses options. |
| `fmt.blood` | `fmt.rs` | not compared | |
| `model.blood` | `tree.rs` | not compared | Arena of nodes, one name buffer, children as ranges. |
| `hardlink.blood` | `tree.rs` | not compared | Lowest common directory of each inode. Blood also has a batch form for its summary. |
| `scan.blood` | `scan.rs`, `sys.rs` | same | |
| `scan/entries.blood` | `scan/worker.rs` | same | One classifier for every listing. Blood repeats it without the rarely used options for Linux. |
| `scan/walk.blood` | `scan/worker.rs`, `scan/farm.rs` | same | The farm stats one huge directory on up to 8 threads. |
| `scan/tree.blood` | `scan.rs` | same, except below | All seeds are walked in one round. Blood takes 128 at a time and starts its workers again for each round. |
| `summary.blood` | `scan/worker.rs` (`hide`), `report.rs` | replaced | Blood keeps separate records for bounded views. Heme uses the same bound (the largest files of each worker) but feeds the tree, so one report serves both. Peak memory is lower than Blood's (see below). |
| `sum_fast.blood` | none | missing | A second walker for `-s` on Linux only. Its results are the same. It is not ported yet, and there was no Linux machine to measure it on. |
| `forest.blood` | `main.rs`, `tree.rs` (`dedupe`) | not compared | |
| `report.blood` | `report.rs` | not compared | |
| `ncdu.blood` | `ncdu.rs` | not compared | |
| `view.blood`, `tui.blood` | `tui.rs` | same | |
| `pkg/walk` | `heme-walk` | same | |
| `pkg/terminal` | `heme-terminal` | same | |

## Test map

| Blood | Tests | Heme | Ported |
|---|---|---|---|
| `du_tests.blood` | 28 | | not started |
| `du_scan_tests.blood` | 29 | | not started |
| `du_cli_tests.blood` | 29 | | not started |
| `report_parity_tests.blood` | 26 | | not started |
| `sum_fast_tests.blood` | 14 | | not started |
| `du_ncdu_tests.blood` | 11 | | not started |
| `du_tui_tests.blood` | 11 | | not started |
| `cli_path_fidelity_tests.blood` | 1 | | not started |

The tests below were written for the port and do not replace these.

## Measurements

macOS ARM64, the trees of `benchmarks/workloads/hdu.toml`, the lowest of 15 runs on a busy machine
(load above 150). Millions of instructions, CPU ms, peak RSS MiB:

| Arguments | Blood | Heme |
|---|---|---|
| `-sk tree` | 2655 / 500 / 5.5 | 2645 / 450 / 4.5 |
| `-k tree` | 2660 / 510 / 5.8 | 2654 / 510 / 4.6 |
| `-0 tree` | 2809 / 470 / 21.8 | 2861 / 520 / 13.9 |
| `-sk flat` | 1067 / 120 / 3.0 | 1065 / 120 / 2.0 |
| `--no-tui tree` | 2657 / 490 / 5.8 | 2428 / 500 / 4.9 |

The CPU times are too noisy to tell a difference. `-0` needs 2 % more instructions; the cause has
not been profiled.

## Differences from Blood

- The title in `--help` does not say "pure-Blood".
- After `--help` or `--version`, Blood rejects an operand that is not UTF-8 if an unknown option
  comes before it. hdu prints the help or the version.
- Totals above 2^64 bytes saturate at a different point. This needs an import with impossible sizes.
- `--completions SHELL` prints the help page, as Blood does.
- Windows is not supported.

## Tests

- `conformance/cases/hdu.toml`: arguments, `du` lines, paths, and import errors.
- `tests/views.rs`: every view that prints the scan time, against recorded Blood output with the
  time masked. The runner cannot mask it.
- `tests/oracle.rs`: random trees, options, imports, and arguments against the Blood binary.
  Needs `HEME_BLOOD_BIN`.
- `tests/tui.rs`: the browser on a pseudo-terminal, including a comparison with Blood of text and
  colours after every key of a scripted session, and of every byte for an imported tree.
- `scan/farm.rs`: the threaded `stat` gives the same entries in the same order as one thread. The
  test also runs on macOS, where the tool itself does not use the threads.
- `tests/process.rs`: the cases of Blood's `manifests/bdu.json` (early close, interrupt, closed and
  full stdout, terminal), hard links, cycles, descriptor limits, long paths, and permissions.

## Not verified

- Behaviour on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`.
- Bind mounts, `/proc` and `/sys` exclusion, firmlinks with `-x`, and dataless iCloud files.
- The heartbeat line and the "slow" status, which need a directory that blocks for two seconds.
