# hdu

Port of `bdu` 0.1.3 (`apps/bdu`) at the pinned commit, translated by `blood2rs`. Each file of Blood is the Rust file of the same name.
The walk is in [heme-walk](heme-walk.md), the terminal in [heme-terminal](heme-terminal.md), the options in [heme-cli](heme-cli.md).
The first port, written by hand, is at the tag `before-conversion`.

## Blood's design

- One or more operands become ranked lists, `--tree`, `--flat`, `--by-ext`, `--json`, paths, or GNU `du` lines, or an interactive browser when
  hdu runs alone on a terminal. ncdu JSON v1 is read and written. Names are raw bytes in both directions.
- Listing: `getattrlistbulk` on macOS, with a `stat` where an attribute is missing; `getdents64` and `statx(DONT_SYNC)` on Linux.
- Up to 32 workers steal work from each other, after a chain of single directories on one. `-L` uses one, because the set of visited targets
  depends on the order. On Linux several threads `stat` one large flat directory.
- Everything is opened relative to pinned parent descriptors. Bounded views stream into a summary; the others build an arena of nodes.
- Each inode counts once. The bytes of a hard-linked file belong to the lowest directory that holds all of its names. `-l` counts every name.
- The browser scans on a thread of its own, so it paints before the scan starts and can end while a system call hangs. Deleting opens each
  parent with `O_NOFOLLOW` and never follows a link.

## Hand edits

`blood2rs` writes everything in `src` except `lib.rs`, `bin.rs`, and these places:

| Place | Edit | Reason |
| --- | --- | --- |
| `forest.rs` | `PendingId` wraps `FileId` in the two pending sets and hashes its three fields in order | `heme-rt` does not implement Blood's `Hash` derive for `FileId`. |
| `main.rs`, `tests/du_cli.rs` | "pure-Blood" is not in the title of `--help` | It is not written in Blood. |
| `ncdu.rs`, `import_ncdu_inner` | the device index is worked out in front of the call that uses it | Rust lends the tree for changing only once at a time. The fields before it read locals. |
| `sum_fast.rs`, `fast_process_chunk` and `fast_process_sum_chunk` | the buffer of a chunk is taken out of the scratch and put back; the body stands in `.._lent` | The names of a chunk are read while the rest of the scratch changes. |
| `report.rs`, `render_human_src` | the two lists are dropped once `--flat` has merged them | Blood frees them there, Rust at the end of the block: 1.19 times the peak of Blood with 800,000 rows, 1.02 with the edit. |

## Differences

- The program calls itself `hdu`, and `--help` does not say "pure-Blood".
- Windows is not supported. The parts of the source for it are translated where they compile, and nothing calls them.

## Limitation taken over from Blood: a terminal that is not restored

Blood's `bdu` and `bpm` behave in the same way. It is a limitation of the terminal guard in Blood's `std`, not a difference from ncdu or `du`.

**When.** All three have to come together:

1. macOS. Linux clears the flags of a signal at `exec`, macOS keeps them.
2. The program that starts hdu handles the signal with `SA_SIGINFO`, and does not make its action a plain default one before `exec`. `cargo nextest` does this;
   shells do not.
3. hdu ends by that signal (`SIGTERM`, `SIGINT` from outside, `SIGHUP`, `SIGQUIT`), or is stopped by `SIGTSTP`.

**What.** The terminal stays in raw mode on the alternate screen, with the cursor hidden and mouse reports and bracketed paste on. Leaving with `q` or Ctrl-C is not
affected: Ctrl-C is a key in raw mode.

**Repair.** `reset`. It sends the full reset (`ESC c`) and sets the line modes. `stty sane` repairs only the line modes: typing works again, but the screen, the
cursor and the mouse reports stay as they are.

**Cause.** `std/rt/term_exit/signal.blood`, line 693, installs its handler only where the action is the default one *and* has no `SA_SIGINFO`. A default action with that flag
is taken for a handler of somebody else.

**How to reproduce it** (`bdu` and `bpm` 0.1.3 of Blood 0.0.23, macOS 27.0, arm64; with `wrapped` the terminal was left in 6 of 6 runs, without it in 0 of 6):

```c
// wrapped.c: cc -o wrapped wrapped.c
#include <signal.h>
#include <string.h>
#include <unistd.h>
static void h(int s, siginfo_t *i, void *c) { (void)s, (void)i, (void)c; }
int main(int n, char **argv) {
  struct sigaction a;
  memset(&a, 0, sizeof a);
  a.sa_sigaction = h;
  a.sa_flags = SA_SIGINFO | SA_RESTART;
  sigaction(SIGTERM, &a, 0);
  return n > 1 ? execvp(argv[1], argv + 1) : 2;
}
```

1. In one terminal: `./wrapped bdu .`
2. In another: `kill -TERM PID`, with the process id of that `bdu`.
3. The first terminal is left as described above. `bdu .` without `wrapped` restores it.

This has not been reported to Blood.

## Changes from the first port

- A terminal is no longer restored in the case above. The first port did restore it.
- White space around a size (`-B`, `-t`, `--min-bytes`) is what Blood takes for it: tab, line feed, form feed, carriage return and space.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `du_tests.blood` | `tests/du.rs` | 28 |
| `du_scan_tests.blood` | `tests/du_scan.rs` | 29 |
| `du_cli_tests.blood` | `tests/du_cli.rs` | 30 |
| `report_parity_tests.blood` | `tests/report_parity.rs` | 26 |
| `sum_fast_tests.blood` | `tests/sum_fast.rs` | 14 |
| `du_ncdu_tests.blood` | `tests/du_ncdu.rs` | 12 |
| `du_tui_tests.blood` | `tests/du_tui.rs` | 12 |
| `cli_path_fidelity_tests.blood` | `tests/cli_path_fidelity.rs` | 1 |

152 upstream tests, 0 without a Rust test. Tests with a time limit keep the limit of Blood. CI runs three of them alone and, when one fails, up to three times, because the machine is shared:
the two that must end within 20 ms, and the one that must wake within 2 ms. On a loaded Mac, Blood itself failed the one of 2 ms in 4 of 10 runs, and the
translation in 15 of 100.

## Checks

- `conformance/cases/hdu.toml` against Blood run beside it: 126 of 126 on Linux x86-64, 126 of 126 on Linux ARM64, 126 of 126 on macOS ARM64.
- Random trees, options and damaged imports against Blood, with the release build: 1,700 runs on the three systems, 0 differences.
- White space of 14 kinds around the sizes of five options, against Blood: 350 runs, 0 differences.

- `tests/views.rs`: every view that prints the time of the scan, against recorded output of Blood with the time masked.
- `tests/oracle.rs`: random trees, options, imports and arguments against Blood. Needs `HEME_BLOOD_BIN`.
- `tests/tui.rs`: the browser on a pseudo-terminal, with a comparison of the screen after every key and of every byte.
- `tests/process.rs`: early close, interrupts, closed and full output, hard links, cycles, descriptor limits, long paths, permissions.

How the translation was compared with Blood, on macOS ARM64:

| Crate | Functions, by the code of both compilers | Calls with every argument equal | Functions, by their conditions |
| --- | --- | --- | --- |
| `hdu` | 463, 0 without a partner | 3525 of 4637 | 487 |

What differs was read against the source: branches of other systems, library calls that one side puts in place, and other ways to write the same. Of the calls that are not in the
third column, most have one argument or none, or belong to `std`, which has other forms in Rust. Nothing that the converter dropped is without a reason (`reads.py`), and no number got
its type from Rust's default where the result depends on it (`numfb.py`).

## Performance

67 combinations of options and inputs against Blood, five runs each on a loaded Apple M-series Mac (load about 252), with the release profile of this repository.
macOS counts the instructions of the kernel, too, and there are more of them on a busy machine: Blood took 739 million for `--si -j1` of hdu in one series and 1,187 in another.
So the ratios can be compared, and the numbers of two series cannot. Times are not given.

`--si -j1` (1.18), `--sort name -j1` (1.11) were over 1.10 times the instructions in the first measurement. With 25 runs each they were not, and those numbers stand here.

| Heme / Blood | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.95 | 0.96 | 1.10 |
| Peak memory | 0.94 | 0.94 | 1.16 |

| Case | Instructions, Blood / Heme (millions) | Peak memory, Blood / Heme (MiB) |
| --- | --- | --- |
| `-sk -j1` | 1178 / 1139 | 8.4 / 7.9 |
| `-0 -j1` | 1267 / 1216 | 14.9 / 14.5 |
| `--tree -j1` | 1241 / 1198 | 13.7 / 14.2 |
| `--json --by-ext -j1` | 1198 / 1156 | 9.9 / 9.3 |
| `-L -j1` | 1620 / 1567 | 8.7 / 8.0 |
| `-f` | 91 / 91 | 9.5 / 7.2 |
| `--time -j1` | 1872 / 1822 | 14.0 / 14.1 |

Peak memory of `-0 tree` with all workers on Linux x86-64 (4 processors, medians of 9 runs, MiB):

| Files | Blood | Heme | Heme / Blood |
| --- | --- | --- | --- |
| 40,000 | 10.2 | 9.6 | 0.94 |
| 80,000 | 15.3 | 14.6 | 0.95 |
| 160,000 | 26.1 | 25.5 | 0.98 |
| 320,000 | 47.3 | 46.7 | 0.99 |
| 640,000 | 89.8 | 89.2 | 0.99 |

With one worker (`-j1`) the share grows slowly with the tree: 0.92 at 40,000 files and 1.08 at 640,000. The reason is not known.

`-f` of 800,000 files in 8,000 directories (37 MB of JSON), macOS ARM64, medians of 3 runs:

| Output | Instructions, Blood / Heme (millions) | Peak memory, Blood / Heme (MiB) |
| --- | --- | --- |
| `--json` | 1695 / 1541 | 104.1 / 104.6 |
| `--flat --top 1000000` | - | 221.6 / 226.1 |
| `--paths-only` | - | 169.5 / 169.8 |

Up to 2026-12-28 the memory was 1.8 to 2.6 times that of Blood, because the list of children was copied for each directory (see `reserve` in [blood-vs-rust.md](../blood-vs-rust.md)).

## Not verified

- Bind mounts, `/proc` and `/sys` exclusion, firmlinks with `-x`, and dataless iCloud files.
- The heartbeat line and the "slow" status with a kernel that really blocks. The tests delay a hook.
