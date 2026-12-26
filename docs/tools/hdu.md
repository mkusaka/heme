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
| Memory | bounded views stream into a summary, the others build an arena of 32-byte nodes | same |
| Large flat directory, Linux | several threads `stat` one directory | same |

`-L` uses one worker, as in Blood, because the set of visited targets depends on the order.

The browser scans on its own thread, so it paints before the scan starts and quits within 12 ms
even if a system call hangs. Deleting opens each parent with `O_NOFOLLOW` and never follows a link.
The terminal is restored on exit, on SIGINT, SIGTERM, SIGHUP, and SIGQUIT, and while suspended.

## Port map

Blood files are under `apps/bdu`, Heme files under `crates/heme-du/src`. The port keeps Blood's names,
functions and flat namespace, so both can be read side by side. `u64` is `usize` throughout.

| Blood | Heme | State | Note |
|---|---|---|---|
| `main.blood` | `app.rs`, `main.rs` | same | |
| `fmt.blood` | `fmt.rs` | same | |
| `model.blood` | `model.rs` | same | |
| `hardlink.blood` | `hardlink.rs` | same | |
| `scan.blood` | `scan.rs` | same | The slots of the progress line are an array, not eight structs of four. |
| `scan/entries.blood` | `scan/entries.rs` | same | A second listing buffer, which Blood never uses, is left out. |
| `scan/walk.blood` | `scan/walk.rs` | same | The code that Blood repeats for the peeled root and for a worker is one function. The threads of the stat farm are always real, so the guards for tasks that run inline are gone. |
| `scan/tree.blood` | `scan/tree.rs` | same | |
| `summary.blood` | `summary.rs` | same | |
| `sum_fast.blood` | `sum_fast.rs` | same | Linux only. A frame owns its open directory instead of a raw number. |
| `forest.blood` | `forest.rs` | same | |
| `report.blood` | `report.rs` | same | |
| `ncdu.blood` | `ncdu.rs` | same | |
| `view.blood`, `tui.blood` | `view.rs`, `tui.rs` | same | |
| `std/cli` (the parts used) | `args.rs`, `help.txt` | condensed | One table of options. The help page is a text file. |
| `std/json` (the parts used) | `json.rs` | condensed | Reads one value at a time, as Blood's cursor does. |
| `std/os`, `std/sys`, `std/path`, `std/sync`, `std/tasks`, `std/io` (the parts used) | `os.rs`, `sys.rs`, `path.rs`, `sync.rs`, `std_misc.rs` | replaced | Thin layers over `libc` and the standard library. Paths follow the POSIX rules only. |
| `pkg/walk` | `heme-walk` | same | |
| `pkg/terminal` | `heme-terminal` | same | |

## Test map

| Blood | Tests | Heme | Ported |
|---|---|---|---|
| `du_tests.blood` | 28 | `tests/du.rs` | 28 |
| `du_scan_tests.blood` | 29 | `tests/du_scan.rs` | 29 |
| `du_cli_tests.blood` | 29 | `tests/du_cli.rs` | 29, one in part |
| `report_parity_tests.blood` | 26 | `tests/report_parity.rs` | 26 |
| `sum_fast_tests.blood` | 14 | `tests/sum_fast.rs` | 14 |
| `du_ncdu_tests.blood` | 11 | `tests/du_ncdu.rs` | 11 |
| `du_tui_tests.blood` | 11 | `tests/du_tui.rs` | 11 |
| `cli_path_fidelity_tests.blood` | 1 | `tests/cli_path_fidelity.rs` | 1 |

A test has the name of the original in lower case, with every other character as `_`. What differs:

- "Windows drive roots, UNC roots, ..." only checks the POSIX half. Heme has no Windows path rules.
- The lock-free stealing test counts an idle sibling by hand in Blood. Here a second worker really
  waits, and gets one of the two jobs that are given away.
- Tests with a time limit accept the best of eight runs, because other processes may take the
  processor. The limits themselves are Blood's; `HEME_TEST_TIME_SCALE` (default 1) multiplies them on
  machines that wake threads late. A failure prints every stage and how long a bare 12 ms wait took.
- Two browser tests need a scan that ends before the event loop starts. Blood runs them with tasks
  that end before their caller goes on; here a switch that only tests can set makes the loop wait.
- Tests that return at once outside Linux do so here too: the farm, `sum_fast` and kernel file systems.

The tests below were written for the port and do not replace these.

## Measurements

macOS ARM64, the trees of `benchmarks/workloads/hdu.toml`, the lowest of 12 runs with one worker,
because the count of instructions varies by a fifth with more on a busy machine (load above 100).
Millions of instructions, CPU ms, peak RSS MiB:

| Arguments | Blood | Heme |
|---|---|---|
| `-j1 -sk tree` | 2318 / 260 / 3.8 | 2311 / 260 / 2.8 |
| `-j1 -k tree` | 2321 / 280 / 3.9 | 2314 / 270 / 3.0 |
| `-j1 -0 tree` | 2476 / 300 / 19.7 | 2451 / 300 / 15.2 |
| `-j1 --tree tree` | 2443 / 280 / 13.9 | 2420 / 280 / 12.2 |
| `-j1 --json --by-ext tree` | 2347 / 290 / 3.9 | 2337 / 280 / 2.9 |
| `-sk flat` | 1056 / 120 / 3.0 | 1054 / 120 / 2.0 |

Linux ARM64 (Debian 13 in a virtual machine with 4 processors), all workers, the median of 40 runs,
wall ms / CPU ms. The machine was shared, so differences of 20% between equal programs occur:

| Arguments | Blood | Heme |
|---|---|---|
| `-0 tree` | 136 / 270 | 119 / 277 |
| `-k tree` | 121 / 359 | 128 / 401 |
| `-sk tree` | 171 / 429 | 166 / 453 |
| `-sk flat` | 56 / 114 | 55 / 122 |

The processor count is asked once per process, as in Blood. The tree scan needs it for each directory,
and on Linux one answer reads the cgroup files: asking each time took `-0 tree` to 632 CPU ms.

## Differences from Blood

- The title in `--help` does not say "pure-Blood".
- After `--help` or `--version`, Blood rejects an operand that is not UTF-8 if an unknown option
  comes before it. hdu prints the help or the version.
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
- `tests/process.rs`: the cases of Blood's `manifests/bdu.json` (early close, interrupt, closed and
  full stdout, terminal), hard links, cycles, descriptor limits, long paths, and permissions.

## Not verified

- Bind mounts, `/proc` and `/sys` exclusion, firmlinks with `-x`, and dataless iCloud files.
- The heartbeat line and the "slow" status with a kernel that really blocks. The tests delay a hook.
