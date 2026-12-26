# hbat

Port of Blood's `bbat` (`apps/bbat` and `pkg/ansi`, v0.0.23): a `cat` clone behind `bat 0.26`'s command line,
with syntax highlighting for 24 languages, git change marks, line ranges and a pager.
The crate is `crates/heme-bat`. The reference is the output of the pinned `bbat` binary, not `bat`.

## How it works

- **Highlighting.** One hand-written line lexer per language family, with byte tables and a small `LexState` carried
  between lines. For the C family, JSON, JavaScript, Python and CSS a combined loop scans and prints in one pass;
  other languages and options go through a list of token spans.
- **Printing.** Rows are built in a fixed scratch buffer with 32-byte copies. Theme escapes are baked once per file,
  equal neighbours share one, and color stays open over spaces.
- **Line ranges.** Skipped lines only update the lexer state, with shortcuts for lines that cannot open a construct.
- **Input.** Regular files from 64 KiB are mapped, everything else is read into one reused buffer. There is no
  parallelism, as in Blood.
- **Pager.** It starts when the first byte is ready. A bounded probe renders an input first, so one that prints nothing
  opens no pager. A watcher thread interrupts a blocking `open` or `read` with `SIGCHLD` once the pager is gone.
- **Git.** `git diff -U0` runs only when `.git` exists in a parent directory. Replies over 4 MiB and hunks past line
  4,194,304 are dropped whole.

## Behavior worth knowing

All of these come from `bbat` and are kept.

- `-l` and themes that do not exist exit with 1; other command line errors exit with 2.
- `--strip-ansi=auto` does nothing on a raw pipe, because that path never picks a language.
- `--completions SHELL` and `--help-all` are hidden and unfinished: they print their text as an error and exit with 2.
- `\é` in a string colors only the first byte of `é` as an escape.
- Options after the first `--help` or `--version` are still validated.
- `--color=always` on binary input prints a warning instead of the content.
- Widths follow Unicode 18.0.0, one scalar at a time, so an emoji ZWJ sequence counts each part.

## Differences

- Names in messages: `hbat` instead of `bbat`, including the functions in the completion scripts.
- A `SIGPIPE` disposition of "ignore" inherited by `hbat` is not passed on to the pager; it starts with the default.
- Windows is not supported.

No option is unimplemented.

## Port map

Blood files are under `apps/bbat` unless noted; Heme files are under `crates/heme-bat/src`. "Same" means the same
algorithm, fast paths, buffer reuse and data layout.

| Blood | Heme | State | Notes |
|---|---|---|---|
| `main.blood` | `main.rs`, `app.rs`, `input.rs` | same | Probe before paging, reused buffers, mapping from 64 KiB, `EAGAIN` retry, terminal and descriptor aliases. The unit-test-only `InputWait.Direct` mode is left out. Descriptors closed at startup are recorded before the Rust runtime reopens them. |
| `io_pager.blood`: sinks, pager, terminal | `sink.rs`, `app.rs` | same | |
| `io_pager.blood`: watcher | `watch.rs` | replaced | Same `SIGCHLD` handler, signal mask and repeated signal. An atomic flag and thread parking stop the thread instead of two pipes. |
| `cli.blood`, `std.cli` | `cli.rs` | replaced | A parser for exactly these options, with the same messages and suggestions. |
| `detect.blood` | `detect.rs` | same | |
| `theme.blood` | `theme.rs` | same | |
| `types.blood` | `types.rs`, `buf.rs` | same | The `emit: bool` argument of the lexers is a generic receiver (`Tokens`), so the state-only pass is compiled separately. |
| `lut.blood` | `lut.rs`, `simd.rs` | same | `find_byte_fast` uses [`heme-simd`](heme-simd.md). Searches for two or three bytes use the `memchr` crate (replaced). |
| `render.blood`, `render/chrome.blood` | `render/mod.rs` | same | |
| `render/lines.blood` | `render/lines.rs` | same | Scratch slots, cached panel, plain, decorated and wrapped rows. |
| `render/lines/emit.blood` | `render/emit.rs` | same | All combined emitters, with and without wrapping. |
| `lex/cfamily.blood`, `lex/cfamily/keywords.blood` | `lex/cfamily.rs` | same | |
| `lex/data.blood` | `lex/mod.rs` | same | |
| `lex/data/config.blood` | `lex/config.rs` | same | JSON, YAML, TOML |
| `lex/data/markup.blood` | `lex/markdown.rs` | same | Markdown, Dockerfile, diff, INI |
| `lex/script.blood` | `lex/make.rs` | same | |
| `lex/script/{shell,sql,python}.blood` | `lex/{shell,sql,python}.rs` | same | |
| `lex/web.blood`, `lex/web/{js,markup}.blood` | `lex/{web,js,html}.rs` | same | |
| `pkg/ansi/scan.blood` | `ansi.rs` | replaced | Same results. One general path with a shortcut for plain CSI sequences and `memchr` as the search, instead of the staged copy buffer and vector string scan. Stripping costs 0.99x and passing escapes through 0.95x of Blood's CPU time, so the extra paths were not carried. |
| `std.unicode` width | `width.rs` | replaced | A two-stage table of the same Unicode version. |
| `std.sys` files, mapping, `poll`, spawning | `memmap2`, `rustix`, `std::process` | replaced | The same system calls. |
| Windows support | - | missing | Windows is not a target. |

The replacements were judged by whole runs, not in isolation.

## Performance

CPU is user plus system time and memory is peak RSS: medians of ten `benchmarks/run.py` runs on an ARM64 Mac under
load. "Before" is the first version of this port, which rendered large files on several threads.

| Workload | Blood | Before | Now | Now / Blood | Instructions, Blood / now |
|---|---|---|---|---|---|
| highlight-rust | 59.8 ms, 17 MiB | 70.2 ms, 57 MiB | 56.3 ms, 16 MiB | 0.94x CPU | 939M / 808M |
| decorated-json | 31.1 ms, 16 MiB | 55.7 ms, 56 MiB | 31.5 ms, 15 MiB | 1.01x CPU | 507M / 481M |
| small-file | 2.6 ms, 3 MiB | 2.4 ms, 2 MiB | 2.6 ms, 2 MiB | 1.00x CPU | 17M / 17M |
| plain-pipe | 2.3 ms, 3 MiB | 2.3 ms, 2 MiB | 2.3 ms, 2 MiB | 1.00x CPU | 17M / 17M |

Wall time of large files went up with the removal of the threads: 33.5 ms before and 67.0 ms now for highlight-rust,
where Blood needed 71.5 to 120 ms.

Generated 5 MB inputs in 22 languages take 0.51 to 1.04 times Blood's CPU time, and other options 0.76 to 1.06 times.
Above 1.00 in at least one run are YAML (1.00 to 1.04), Zig (0.98 to 1.02), shell (0.97 to 1.01), `-H` over every line
(0.99 to 1.06) and `-s` (0.97 to 1.06). Instructions were counted for YAML and `-H`: both execute fewer than Blood.

## Test map

Every upstream test is one Rust test with the same input and checks, named after the original.

| Blood test file | Tests | Rust file (`src/tests/`) | Ported | Not ported |
|---|---|---|---|---|
| `bbat_lex_tests.blood` | 116 | `lex.rs` | 116 | 0 |
| `bbat_cli_render_tests.blood` | 118 | `cli_render.rs` | 118 | 0 |
| `cli_path_fidelity_tests.blood` | 2 | `cli_path_fidelity.rs` | 2 | 0 |
| `detect_git_tests.blood` | 3 | `detect_git.rs` | 3 | 0 |
| `io_pager_tests.blood` | 18 | `io_pager.rs` | 17 | 1 |
| `pkg/ansi/scan_tests.blood` | 19 | `ansi.rs` | 19 | 0 |

- Not ported: "open_cloexec_pipe lifts descriptors above stdio and watch_err_signaled observes failure marker". The
  watcher has no pipes and no failure marker.
- Left out of ported tests: the Windows halves of one path test and of `git_diff_child_env`, and the `InputWait.Direct`
  step of one pager test, which only Blood's tests use.
- `Command` hides its settings, so the `pager_command` test checks the streams, group and session of a started child.
- `sequence_end_slow` is tested without the CSI shortcut. `strip_into_general` has no separate counterpart, so its
  checks run `strip_into`.
- Blood forks for tests that change signals, descriptors or the environment. Here `child.rs` starts the test binary
  again; its `entry` test does nothing in a normal run.
- Zero-allocation budgets use a counting allocator, and seeded tests four fixed seeds.
- The test about file names that are not UTF-8 reads such a file only on Linux, as in Blood.

## Verification

- `conformance/cases/hbat.toml`: 447 cases, no known divergences. Every language with LF, CRLF, wrapping and a range
  start; every theme at three color depths; every style component; invalid values for every option that takes one.
- `crates/heme-bat/tests/cli.rs`: terminal output, pager exit status and early quit, FIFOs, Ctrl-C, closed descriptors,
  broken pipes, git repositories, and two randomized invariants (colors never change the text; the combined loops
  match the general path).
- Randomized comparison with the `bbat` binary, using generated sources and options: 4,500 small inputs and 75 inputs
  of 1 MiB or more, without a difference. A second script compares terminal, pager, FIFO, closed-descriptor and git
  runs. These need the oracle, so they are not in the repo.

Linux is only linted (`x86_64-unknown-linux-gnu`); the x86-64 search has not run. The golden file and all comparisons are
from macOS ARM64.
