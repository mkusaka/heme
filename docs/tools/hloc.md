# hloc

Port of `blood-loc` 0.1.0 (`apps/blood-loc`, `pkg/walk`): files, lines, code, comments and blanks for 39
languages.

## How blood-loc works

- Workers take directories from a channel, list them (`getattrlistbulk` on macOS), apply the ignore rules and
  count the files with `openat`, reusing one 256 KiB buffer each.
- The scanner streams 256 KiB chunks. Vector paths classify 64 bytes at a time for plain text, code, block
  comments, markup and YAML; the rest is a state machine. JavaScript and TypeScript keep a scope stack to tell
  a regular expression from a division.
- Ignore rules are indexed by exact name and extension, with Bloom filters in front.

## How hloc works

- `walk.rs`: workers take directories from a queue, list them, filter the entries, queue the subdirectories, and
  then count the files, which are opened relative to their directory. Lists, ignore rules and globs come from
  [heme-walk](heme-walk.md).
- `scan/stream.rs`: files are read in pieces of 256 KiB into one buffer per worker. Whole lines are counted and
  taken off after every read. What a delimiter at the end of a piece needs waits for the next one.
- `scan/mod.rs`: the state machine with the generic rules, driven by the flags in `lang.rs`. `js.rs`, `yaml.rs`
  and `markup.rs` have the parts with their own context.
- `scan/code.rs`, and parts of `yaml.rs` and `markup.rs`: loops over 64 bytes at a time. Text and line ends become
  bits, one addition with carry tells which lines are not blank, and only the bytes that can start or end
  something are looked at one by one.
- `report.rs`: the files are sorted once and grouped by language, and the report is written into one buffer.

## Behavior worth knowing (same as blood-loc)

- Git's ignore files apply outside repositories too. Rules above the walked root apply up to its repository,
  but `/` itself is never read.
- Symbolic links are followed on the command line and nowhere else.
- A path given twice is counted twice.
- Comment detection is lexical: heredocs, shell `case` patterns and similar constructs are not understood.

## Differences

- Shell completion functions are called `_hloc_complete`. The runner rewrites the name before comparing.

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `workers.blood` | `walk.rs` | same | |
| `workers.blood`: `local_eof_dev` | `walk.rs`: `local_device` | same | Linux only, as in Blood |
| `pkg/walk` | [`heme-walk`](heme-walk.md) | same | |
| `scan.blood`: `Lexer`, `Cursor`, `scan_chunk` and its steps | `scan/mod.rs` | same | |
| `scan.blood`: `scan_plain_fast`, `scan_block_fast`, `scan_code_fast`, `Tallies` | `scan/code.rs` | same | |
| `scan.blood`: `scan_markup_fast`, `step_markup` | `scan/markup.rs` | same | |
| `scan.blood`: `scan_yaml_fast` | `scan/yaml.rs` | changed | The bytes of a block are found by comparisons and not by two tables. It takes 0.95 of Blood's time |
| `scan.blood`: `scan_js_fast`, `JsRegex` | `scan/js.rs` | changed | One byte per scope and not four bits. The innermost scope is kept apart, so that it stays in a register |
| `scan.blood`: `count_file`, `count_fd`, `step_stream_buf` | `scan/stream.rs` | same | One function reads both kinds of files |
| `scan.blood`: `find_nn1` to `find_nn4`, `find_nl_or_nul` | `simd.rs`: `find` | same | One generic function |
| `std.simd.u8x32`, `build_tok_lut` | `simd.rs` | same | On [`heme-simd`](heme-simd.md). In a default x86-64 build a set of bytes is found by comparisons, because SSE2 has no table lookup |
| `lang.blood`, `report.blood`, `main.blood` | `lang.rs`, `report.rs`, `main.rs` | same | |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |

User time for one file of 60 MB, as a part of that of blood-loc (macOS on ARM64, best of 5): C, Rust, Python and
YAML 0.91 to 0.96, CSS, HTML, Markdown and TOML 0.98 to 1.03. JavaScript and TSX with regular expressions take
1.1 to 1.2. The loop over their tokens executes as many instructions as Blood's, but needs more cycles. The rest
of the cause is not known.

## Test map

All 45 tests are ported, each to a test with the name of the original.

| Blood test file | Tests | Rust test file | Ported | Not portable |
|---|---|---|---|---|
| `apps/blood-loc/loc_tests.blood` | 45 | `src/tests/*.rs` (44), `tests/process.rs` (1) | 45 | 0 |

`src/tests/rules.rs` has the counts of single texts, `stream.rs` what comes in pieces, `langs.rs` the file names,
`walk.rs` trees and files, and `cli.rs` the command line. The test about `USERPROFILE` needs an environment of its
own and is in `tests/process.rs`.

These checks inside ported tests have no counterpart:

- The sizes of `Cursor` and `ScanState`. Both have 64 bytes in Blood, which keeps them in registers. The loops
  here copy what they need into local variables.
- Paths that are no UTF-8 below a root: like Blood's, these parts only run where the file system accepts them,
  which is not the case on macOS.

## Verification

- Conformance: `heme-conformance hloc`. bconform has no suite for blood-loc.
- 117,000 random files built from tokens of all languages, and 120 files above 256 KiB, gave the same counts per
  file as `blood-loc`, as did the pinned Blood tree.
- 240 random trees with ignore files, repositories, pointer files and global rules (960 runs), and 6,000 random
  command lines, gave the same output.
- `tests/process.rs`: links, permissions, FIFOs, stdout errors, and equal reports for every thread count.
- Not checked: execution on Linux.
