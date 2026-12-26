# hpm

Port of `apps/bpm` 0.1.3. The terminal is in [heme-terminal](heme-terminal.md).

## What it does

- Lists processes to sort (`cpu`, `mem`, `pid`, `name`, `start`), filter, show as a tree, inspect,
  and signal. Without a terminal, or with `--once` or `--json`, it prints one snapshot.
- CPU use is measured between two readings, 200 ms apart for a snapshot, as a share of one core.
- Escapes control characters, bidirectional overrides, and line separators in every output,
  because processes choose their own names.

## Design

| Part | Blood | Heme |
|---|---|---|
| Table, macOS | one `sysctl(KERN_PROC_PID)` per process | one `sysctl(KERN_PROC_ALL)` for all |
| Usage, macOS | `proc_pidinfo` per process | same |
| Arguments | read in both readings of a snapshot | read only in the one that is shown |
| User names, macOS | `dscl` | `getpwuid_r`, once per user |
| User names, Linux | `/etc/passwd` | same |
| Table, Linux | `/proc` | same |
| Screen | `pkg/tui` runtime | same |

A signal is sent only if the pid still belongs to the process that was selected. The start time is
read again just before sending. pid 0 and pids that do not fit are refused, because `kill` would
treat them as groups. Nothing is sent when the footer is too narrow to show the question.

On macOS, other users' processes have no CPU, memory, threads, or arguments unless hpm runs as root.

## Port map

| Blood | Heme | State | Note |
|---|---|---|---|
| `main.blood`, `snapshot.blood` | `main.rs`, `cli.rs` | same | |
| `esc.blood`, `fmt.blood` | `text.rs` | same | Escaping is in `heme-terminal`. |
| `view.blood` | `view.rs` | same | Matching and comparing do not allocate, as in Blood. |
| `tui.blood` | `tui.rs` | same | |
| `procs/procs.blood`, `procs/sys.blood` | `procs.rs`, `sys.rs` | same | |
| `procs/linux.blood` | `linux.rs` | same | |
| `procs/darwin.blood` | `darwin.rs` | same, except below | |
| `darwin.blood`: `darwin_list_pids`, `darwin_kinfo_of` | `table` | replaced | One `sysctl(KERN_PROC_ALL)` returns the same records as one call per pid. |
| `darwin.blood`: `parse_dscl` | `user_name` | replaced | `getpwuid_r` asks the same directory without starting `dscl`. |

With both replacements a snapshot takes about 10 ms of CPU instead of 50 ms, 164 instead of 209
million instructions, and 5.0 instead of 5.3 MiB (macOS ARM64, lowest of 10 runs, busy machine).

## Test map

| Blood | Tests | Heme | Ported | Not ported |
|---|---|---|---|---|
| `bpm_tests.blood` | 57 | `view_tests.rs`, `text_tests.rs`, `main_tests.rs`, `tui_tests.rs` | 57 | 0 |
| `procs_tests.blood` | 35 | `procs_tests.rs`, `linux_tests.rs`, `darwin_tests.rs` | 30 | 5 |

Not ported, because the code they test was replaced:

- "dscl output maps uids to names".
- The four tests of `darwin_list_pids`.

Ported without some of their checks:

- "esc decodes valid UTF-8 and fails closed on invalid byte sequences": names become valid text when
  they are read, so invalid bytes cannot reach the JSON writer.
- "matches keeps exact ascii_lower_str semantics ...": needles with capitals are checked through
  `arrange`, which lowers them as in Blood.
- "run_tui config, NO_COLOR, ...": there is no configuration to check, and the message for a failed
  first reading is not checked.
- "a darwin kinfo_proc record decodes ...": the reader takes only whole records.

Three tests are split into parts next to the code they check: the reused pid, the extreme numbers,
and the refresh interval.

## Differences from Blood

- The completion scripts name this repository's option table as their source.
- Windows is not supported.

## Tests

The process table changes constantly, so most tests are integration tests that look only at
processes they started.

- `conformance/cases/hpm.toml`: arguments, help, completions, and filters that match nothing.
- `tests/snapshot.rs`: fields, sorting, filtering, trees, hostile names, CPU use, and closed output.
  With `HEME_BLOOD_BIN`, every stable field of every process is compared with Blood.
- `tests/tui.rs`: the list on a pseudo-terminal: filter, details, picker, signals sent to the test's
  own children, colours, and terminal restoration. With `HEME_BLOOD_BIN`, the text of the screen is
  compared with Blood after every key at five sizes, and every byte of a session with an empty list
  under four kinds of terminal.

## Not verified

- Behaviour on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`, and the
  `/proc` reader is tested on macOS over a directory laid out like `/proc`.
- Running as root.
