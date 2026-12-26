# hpm

Port of `apps/bpm` 0.1.3 (with the parts of `pkg/terminal` and `pkg/tui` it uses).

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
| User names | `/etc/passwd`, then `dscl` | `getpwuid_r`, once per user |
| Table, Linux | `/proc` | same |
| Screen | `pkg/tui` runtime | a cell grid that writes only what changed |

A signal is sent only if the pid still belongs to the process that was selected. The start time is
read again just before sending. pid 0 and pids that do not fit are refused, because `kill` would
treat them as groups. Nothing is sent when the footer is too narrow to show the question.

On macOS, other users' processes have no CPU, memory, threads, or arguments unless hpm runs as root.

## Differences from Blood

- The completion scripts name this repository's option table as their source.
- On Linux, names come from the system's user database, so directory services such as LDAP work.
  Blood shows a number for those users.
- The terminal is asked only for its background colour and 24-bit colour support. The Kitty
  keyboard protocol is not used.
- Windows is not supported.

## Tests

The process table changes constantly, so most tests are integration tests that look only at
processes they started.

- `conformance/cases/hpm.toml`: arguments, help, completions, and filters that match nothing.
- `tests/snapshot.rs`: fields, sorting, filtering, trees, hostile names, CPU use, and closed output.
  With `HEME_BLOOD_BIN`, every stable field of every process is compared with Blood.
- `tests/tui.rs`: the list on a pseudo-terminal: filter, details, picker, signals sent to the test's
  own children, colours, and terminal restoration. With `HEME_BLOOD_BIN`, the text of the screen is
  compared with Blood after every key at five sizes.

## Not verified

- Behaviour on Linux. The crate and its tests type-check for `x86_64-unknown-linux-gnu`, and the
  `/proc` parsers have unit tests that need Linux to run.
- Running as root.
