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
- **Git (v0.0.28).** The gutter now reads the index and staged blob in process, without a `git` executable. `heme-git` supplies discovery, index and OIDs, `heme-compress` inflates objects, and `heme-diff-lib` groups zero-context hunks. Each side is limited to 4 MiB; LF-only staged text permits CRLF normalization.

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

`gen.py hbat` reports 128 unresolved Git/diff diagnostics. `edits/hbat.patch` binds `detect.rs` and its tests to the available crates and collapses internal errors. In `mods.rs` omit `Error` and `ColorDepth` from the generated runtime imports and in `names/hbat.txt` omit those two types. `root.rs` re-exports the runtime's color enum. `git_blob.rs` is a handwritten subset of `pkg/git` for loose blobs, v2 pack indexes, OFS/REF deltas and LFS. It verifies the final object ID but does not implement all container checks, alternate stores, cross-pack delta bases or the full attributes grammar (only literal and leading-star suffix matches). Compressed reads are bounded at 4 MiB plus 64 KiB. Unsupported objects can leave the gutter empty.

| File | Places | Why |
| --- | --- | --- |
| `io_pager.rs` | 7 | The system calls that the program declares itself (`PagerSigSym`) are in `raw.rs` |
| `io_pager.rs` | 2 | A running child is moved, never copied |
| `io_pager.rs` | 2 | `unsafe` around signal handler installation |
| `tests/io_pager.rs`, `tests/detect_git.rs` | 20 | Test: the same for `fork` and `sigaction` |
| `tests/detect_git.rs` | 1 | Test: `GitEnvTestSys` is in `raw.rs` |
| `tests/io_pager.rs` | 1 | Test: Rust cannot see that `assert!(false)` ends it |

`raw.rs` starts the watching thread and sends the signal. Its two `extern "C"` functions, the thread's start and the handler of
`SIGCHLD`, only call the translated ones.

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bbat_cli_render_tests.blood` | `tests/bbat_cli_render.rs` | 119 |
| `bbat_lex_tests.blood` | `tests/bbat_lex.rs` | 116 |
| `cli_path_fidelity_tests.blood` | `tests/cli_path_fidelity.rs` | 2 |
| `detect_git_tests.blood` | `tests/detect_git.rs` | 6 |
| `io_pager_tests.blood` | `tests/io_pager.rs` | 19 |

All upstream tests are translated. None of them limits allocations. Tests that change signals, descriptors or the environment
fork, so they need a process of their own, as `cargo nextest` gives them.

## Checks

Blood v0.0.28, macOS ARM64: 447/447 golden cases and 278/278 package tests (262 upstream, 16 integration). No new benchmarks.

### Earlier pin only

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
