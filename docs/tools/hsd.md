# hsd

Port of `blood-sd` 0.1.0 (`apps/blood-sd`, which uses `pkg/regex`) at the pinned commit, translated by `blood2rs`. Each file of
Blood is the Rust file of the same name. `Cargo.toml`, the head of `src/lib.rs`, and `src/bin.rs` are written by hand.

## Blood's design

- FIND is matched against about ten special shapes (literal, case-insensitive literal, `^lit$`, one class,
  `(class)sep(class)`, ...), each with its own SIMD search. Other patterns use a flat DFA to find spans and a Pike VM for captures.
- Standard input and files over 256 KiB are processed in blocks of whole lines when the pattern cannot look across a newline.
  Otherwise the whole input is read.
- A file is edited through a sibling temporary: write, `fchmod` to the original's permission bits, sync, rename, sync the
  directory. A file without a match is not touched.
- Symlinks and special files are refused, except in a preview. Single threaded.

## Behavior kept from Blood

- `$` and empty patterns also match after the final newline.
- One invalid backslash escape in REPLACE leaves all backslashes in it literal.
- `--json` counts the replacements of a file even when it could not be written.
- Setuid bits are dropped and hard links are broken by an edit.
- After one file failed, a following `-` stops after its first block and the rest is dropped.

## Differences

- The names of temporary files: see "Names of temporary files (all tools)" in `heme-rt.md`.

- After a file that failed, a following `-` stops after its first block, as in Blood. The first port of hsd wrote the whole stream;
  its test in `tests/cli.rs` now expects what Blood does.

The program is called `hsd` in its messages.

## Hand edits

| File | Places | Why |
| --- | --- | --- |
| `replace.rs` | 1 | Borrows: the work leaves its place and comes back, as in Blood |
| `main.rs` | 3 | A failure of the closure ends this `try` |
| `main.rs` | 1 | Memory, `run_options`: Blood frees a value after its last use, Rust at the end of the block. Without this the whole input stays beside the JSON of a preview |
| `tests/sd.rs` | 1 | Test: the text is only read |
| `replace.rs` | 2 | Speed, `write_gap_and_repl32`: the condition above has made sure of the 32 (64) bytes at `pos` and the 64 (96) at `wp`, and `gap` is at most 32 (64); with both parts cut out first, the compiler drops the checks of the loads and stores |
| `literal.rs` | 2 | Speed, `fast_byte_replace_inplace`: the 64 bytes of a round are cut out once, so its two loads and two stores need no check of their own |

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/blood-sd/class_tests.blood` | 2 | `tests/class.rs` | 2 |
| `apps/blood-sd/cli_path_fidelity_tests.blood` | 1 | `tests/cli_path_fidelity.rs` | 1 |
| `apps/blood-sd/literal_tests.blood` | 12 | `tests/literal.rs` | 12 |
| `apps/blood-sd/pivot_tests.blood` | 3 | `tests/pivot.rs` | 3 |
| `apps/blood-sd/preview_tests.blood` | 1 | `tests/preview.rs` | 1 |
| `apps/blood-sd/regex_tests.blood` | 22 | `tests/regex.rs` | 22 |
| `apps/blood-sd/sd_tests.blood` | 15 | `tests/sd.rs` | 15 |
| `apps/blood-sd/stream_tests.blood` | 6 | `tests/stream.rs` | 6 |
| Total | 62 | | 62 |

## Earlier checks (Blood v0.0.25)

- Upstream tests: 61 of 61 on macOS ARM64, Linux ARM64 and Linux x86-64. The one limit on allocations is checked. The tests beside them,
  which start the program (`tests/cli.rs`), pass on all three too.
- `heme-conformance --live hsd`: 476 of 476 on all three.
- Random comparison with `blood-sd`, without a difference on all three: 10,500 runs on patterns, replacements, options, files and standard
  input, 700 on replacements of one to three bytes around the ends of vectors, and 64 command lines with bytes that are not UTF-8.
- Every vector operation that hsd uses gave the same results as Blood on macOS ARM64.
- Clippy without a warning on macOS ARM64 and Linux x86-64.

## Performance

Instructions against `blood-sd` in 223 cases on macOS ARM64, with the release profile of this repository. 95 of the cases have text
that is mostly not ASCII. The mean is 0.93, and peak memory is never above that of Blood. Four cases take more than 1.10 times as many,
at most 1.11 (median of 21 runs):

| Input | Pattern | Instructions |
| --- | --- | --- |
| Lines of ASCII with one wide character each | `р[а-я]+` | 1.11 |
| the same | `語.` | 1.11 |
| the same | `-p` with `р[а-я]+` | 1.11 |
| ASCII with a few words that are not | `語.` | 1.10 |

This is a known difference. The algorithm is Blood's: such a search takes the automaton one byte at a time (`find_all_direct_into` of
`heme-regex`). For each byte rustc checks a second time that the position is inside of the text, and it keeps the start of the match in
memory and not in a register. The CPU time of these cases is 0.94 to 1.06 times that of
Blood.
