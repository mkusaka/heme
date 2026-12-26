# hdu

Port of `apps/bdu` 0.1.3 (with the parts of `pkg/walk` and `pkg/terminal` it uses).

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
| Parallelism | up to 32 workers with work stealing | up to 32 workers; busy ones give the shallowest half of their stack to idle ones. The first 16 directories run on the main thread |
| Opening | relative to pinned parent descriptors | same, with a budget from `RLIMIT_NOFILE` and a fallback to full paths |
| Memory | a separate streaming summary for bounded views | one tree for every view. For bounded views, workers count files that cannot be shown without storing them |
| Large flat directory, Linux | several threads `stat` one directory | not ported; one thread per directory |

`-L` uses one worker, as in Blood, because the set of visited targets depends on the order.

The browser scans on its own thread, so it paints before the scan starts and quits within 12 ms
even if a system call hangs. Deleting opens each parent with `O_NOFOLLOW` and never follows a link.
The terminal is restored on exit, on SIGINT, SIGTERM, SIGHUP, and SIGQUIT, and while suspended.

Blood has two code paths for the same report, and they differ slightly. `View::summary` keeps the
differences of its streaming path: entries that could not be statted are not rows, equal files are
ordered by parent directory, and errors name the operand as typed.

## Differences from Blood

- The title in `--help` does not say "pure-Blood".
- After `--help` or `--version`, Blood rejects an operand that is not UTF-8 if an unknown option
  comes before it. hdu prints the help or the version.
- Totals above 2^64 bytes saturate at a different point. This needs an import with impossible sizes.
- The browser asks the terminal for fewer features. It does not use the Kitty keyboard protocol,
  in-band resize reports, or mouse movement.
- `--completions SHELL` prints the help page, as Blood does.
- Windows is not supported.

## Tests

- `conformance/cases/hdu.toml`: arguments, `du` lines, paths, and import errors.
- `tests/views.rs`: every view that prints the scan time, against recorded Blood output with the
  time masked. The runner cannot mask it.
- `tests/oracle.rs`: random trees, options, imports, and arguments against the Blood binary.
  Needs `HEME_BLOOD_BIN`.
- `tests/tui.rs`: the browser on a pseudo-terminal, including a comparison of text and colours with
  Blood after every key of a scripted session.
- `tests/process.rs`: the cases of Blood's `manifests/bdu.json` (early close, interrupt, closed and
  full stdout, terminal), hard links, cycles, descriptor limits, long paths, and permissions.

## Not verified

- Behaviour on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`.
- Bind mounts, `/proc` and `/sys` exclusion, firmlinks with `-x`, and dataless iCloud files.
- The heartbeat line and the "slow" status, which need a directory that blocks for two seconds.
