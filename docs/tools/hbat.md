# hbat

Port of Blood `bbat` 0.1.0 (`apps/bbat`) at the pinned commit, translated by `blood2rs`: a `cat` clone behind the command line
of `bat 0.26`, with syntax highlighting for 24 languages, git change marks, line ranges and a pager. Each file of Blood is the
Rust file of the same name. `Cargo.toml`, the head of `src/root.rs`, `src/bin.rs` and `src/raw.rs` are written by hand. Escape
sequences are `pkg/ansi` (`heme-ansi`), and the command line is `std/cli` ([heme-cli](heme-cli.md)). The reference is the output
of the pinned `bbat` binary, not `bat`.

## Blood's design

- **Highlighting.** One line lexer per language family, with byte tables and a small `LexState` carried between lines. For the C
  family, JSON, JavaScript, Python and CSS a combined loop scans and prints in one pass; other languages and options go through
  a list of token spans.
- **Printing.** Rows are built in a fixed scratch buffer with 32-byte copies. Theme escapes are made once per file, equal
  neighbours share one, and color stays open over spaces.
- **Line ranges.** Skipped lines only update the state of the lexer, with shortcuts for lines that cannot open a construct.
- **Input.** Regular files from 64 KiB are mapped; everything else is read into one buffer that is used again. There is no
  parallelism.
- **Pager.** It starts when the first byte is ready. A bounded probe renders an input first, so one that prints nothing opens no
  pager. A thread watches the pager and interrupts a blocking `open` or `read` with `SIGCHLD` once it is gone.
- **Git.** `git diff -U0` runs only when `.git` exists in a parent directory. Replies over 4 MiB and hunks past line 4,194,304
  are dropped whole. A process that `git` leaves behind with the pipe open does not hold hbat up.

## Behavior worth knowing (same as bbat)

- `-l` and themes that do not exist exit with 1; other command line errors exit with 2.
- `--strip-ansi=auto` does nothing on a raw pipe, because that path never picks a language.
- `--completions SHELL` and `--help-all` are hidden and unfinished: they print their text as an error and exit with 2.
- `\é` in a string colors only the first byte of `é` as an escape.
- Options after the first `--help` or `--version` are still validated.
- `--color=always` on binary input prints a warning instead of the content.
- Widths follow Unicode 18.0.0, one scalar at a time, so an emoji ZWJ sequence counts each part.

## Differences

- Names in messages: `hbat` instead of `bbat`, including the functions in the completion scripts.
- With a pager, the name of every file that is opened stays in memory until the program ends. Blood keeps it in an arena that it
  frees at once.
- Closed standard streams: standard input is as in Blood. For a closed output see "Closed standard streams (all tools)" in
  [heme-rt](heme-rt.md); here only the text of an error differs, for `/dev/fd/1`.
- Windows is not supported.

No option is unimplemented.

## Hand edits

| File | Places | Why |
| --- | --- | --- |
| `io_pager.rs` | 7 | The system calls that the program declares itself (`PagerSigSym`) are in `raw.rs` |
| `io_pager.rs` | 2 | A running child is moved, never copied |
| `main.rs`, `io_pager.rs` | 4 | `unsafe` around calls of `heme_rt::host` that take the address of a name or a handler |
| `tests/io_pager.rs`, `tests/detect_git.rs` | 17 | Test: the same for `fork` and `sigaction` |
| `tests/detect_git.rs` | 1 | Test: `GitEnvTestSys` is in `raw.rs` |
| `tests/io_pager.rs` | 1 | Test: Rust cannot see that `assert!(false)` ends it |

`raw.rs` starts the watching thread and sends the signal. Its two `extern "C"` functions, the thread's start and the handler of
`SIGCHLD`, only call the translated ones.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bbat_cli_render_tests.blood` | `tests/bbat_cli_render.rs` | 118 |
| `bbat_lex_tests.blood` | `tests/bbat_lex.rs` | 116 |
| `cli_path_fidelity_tests.blood` | `tests/cli_path_fidelity.rs` | 2 |
| `detect_git_tests.blood` | `tests/detect_git.rs` | 3 |
| `io_pager_tests.blood` | `tests/io_pager.rs` | 19 |

All upstream tests are translated. None of them limits allocations. Tests that change signals, descriptors or the environment
fork, so they need a process of their own, as `cargo nextest` gives them.

## Checks

- On macOS ARM64, Linux x86-64 and Linux ARM64: 257 of 257 upstream tests, 16 of 16 tests of `tests/cli.rs`, and 447 of 447 cases of
  `heme-conformance --live hbat`.
- Random comparison with `bbat` on the same three: 5,000 generated sources in all languages with random options and 80 inputs of 1 MiB
  or more, without a difference. A script compares 73 runs with terminals, pagers, FIFOs, closed descriptors, broken pipes and
  repositories, without a difference.
- Colored and squeezed text with wide characters, 1,200 runs of each program in turn: one and the same output. An earlier port differed
  from Blood once in such a case, and nobody knows why.
- 709 commands on inputs of up to 24 MB, 215 of them on text that is mostly or partly not ASCII or not UTF-8, built as for a
  release: the output is the same. On a busy Mac: 0.91 times Blood's instructions and 0.93 times its peak memory
  in the median of all commands, at most 1.07 times the instructions and 1.00 times the memory.
- Instructions of hbat itself when it starts `git` or a pager, with 0 to 200 variables in the environment: 0.91 to 0.94 times Blood's.
- Nothing that the converter drops is without a reason, and no number has a type that Rust chose by itself and
  that matters.
- Clippy without a warning in `heme-bat` and `heme-ansi` on all three.
