# htoml

Port of `btoml` 0.2.0 (`apps/btoml`, `pkg/toml`): converts TOML 1.1 (or 1.0) to JSON, validates it, selects
values by path, and edits and formats documents without losing comments.

## How btoml works

- Validation, JSON output and `--get` run in one pass over the text. Runs of `key = value` lines take fast
  paths that write JSON straight from the source; anything unusual falls back to an exact parser that owns all
  error messages.
- Edits and formatting use a lossless tree of byte spans. A single `--set` of an existing key skips even that
  and scans for the entry. Several edits are collected into one splice pass and replayed one by one if they
  interact.

## How htoml works

- `parse.rs` holds the entry points. `parse/flat.rs` and `parse/fast.rs` read runs of plain `key = value` lines and
  write JSON straight from the source. `parse/document.rs`, `value.rs` and `tree.rs` are the exact parser, which owns
  all error messages.
- `lex.rs` and `text.rs`: strings, numbers and dates. Vectors find the end of a string or a key.
- `cst.rs`: the lossless view, built only from documents that the parser accepted, so it cannot fail.
- `edit/`: several edits are collected into one pass of splices (`batch.rs`). A change of one existing key only looks
  for its entry (`target.rs`).
- `fmt.rs` and `fmt/stream.rs`: one printer that writes while it reads.
- Files are mapped. `save.rs` replaces a file through a synced temporary file in the same directory.

## Behavior worth knowing (same as btoml)

- Exit code 1 means a missing key, a file that needs formatting, or invalid TOML with `--tagged`. Other errors
  give 2.
- A time without seconds (TOML 1.1) gets `:00` in JSON.
- Infinities and NaN are strings in plain JSON. `1e400` is accepted and becomes `"inf"`.
- `a.0` and `a[0]` both index arrays, but only `a[-1]` counts from the end, and `a.0` also names a key.
- `-i` follows links and keeps the permission bits. A link whose name or text is not UTF-8 is refused.
  `-o` replaces a link, and creates new files with mode 0600.
- `--set` and `--del` apply in the order given, but malformed paths are reported by option: first all `--set`,
  then `--set-str`, then `--del`.

## Differences

- Shell completion functions are called `_htoml_complete`. The runner rewrites the name before comparing.
- Temporary files are called `.NAME.heme-tmp-PID-N`.

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `toml/parse/*.blood`: strings and scalars | `lex.rs`, `text.rs`, `parse/value.rs` | same | |
| `toml/parse/*.blood`: `value/fast`, `core/flat`, `core/document` | `parse/fast.rs`, `flat.rs`, `document.rs` | same | |
| `toml/parse/*.blood`: tree | `parse/tree.rs` | same | |
| `toml/json.blood` | `json.rs` | same, except below | |
| `toml/json.blood`: digits of floats | `json.rs`, the `zmij` crate | replaced | Of two shortest numbers that are equally near both take the even one; `{:?}` of Rust takes the other. 45,000 numbers, 857 of them such ties, give the same text |
| `toml/json.blood`: `JsonCursor` | one buffer | replaced | The output is written when it is complete |
| `toml/cst.blood` | `cst.rs` | same | |
| `toml/fmt.blood` | `fmt.rs`, `fmt/stream.rs` | same | |
| `toml/edit.blood`, `edit/*.blood` | `edit/*.rs` | same | |
| `btoml/main.blood` | `options.rs`, `main.rs`, `save.rs` | same | |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |
| `std/rt`: large blocks | [`heme-alloc`](heme-alloc.md) | same | Keeps the memory for many files at that for the largest one |

## Test map

114 of Blood's 116 tests are ported, one for one, in `src/tests/`. Generated documents use eight seeds, as
`blood test` does, but not Blood's random numbers.

| Blood test file | Tests | Rust file | Ported | No counterpart |
|---|---|---|---|---|
| `apps/btoml/btoml_tests.blood` | 35 | `tests/btoml.rs` (28), `args.rs` (7) | 35 | |
| `apps/btoml/cli_path_fidelity_tests.blood` | 2 | `tests/cli_path_fidelity.rs` | 2 | |
| `pkg/toml/toml_tests.blood` | 34 | `tests/toml.rs` | 34 | |
| `pkg/toml/edit_fmt_tests.blood` | 28 | `tests/edit_fmt.rs` | 28 | |
| `pkg/toml/rules_tests.blood` | 15 | `tests/rules.rs`, `model.rs` | 15 | |
| `pkg/toml/cst_path_tests.blood` | 2 | | 0 | 2 |
| Total | 116 | | 114 | 2 |

`tests/world.rs` holds standard streams in memory and changes files behind the back of a run.

No counterpart:

- parse_path reports the byte offset and column of a negative bracket index: `parse_path` is library API that `btoml`
  does not call. Paths are read by `parse_segments` (`path::parse`), which accepts negative indices.
- find_aot_count_with_tail bounds probe steps: it damages the slots of a hash table written by hand. `cst.rs` uses
  `HashMap`.

Parts of ported tests that are left out or differ:

- `JsonCursor.fill` stops at a number of bytes. htoml writes one buffer, so the test of long strings and the generated
  documents check the whole output only.
- In "btoml --check accepts multiple files" and "btoml raw argv preserves non-UTF-8 operand", the parsed options are
  left to the parser. The runs are ported.
- An indent above 64 is refused by the options and not by the printer, so that part of the test runs the command, and
  `indent_cols` has no counterpart.
- The getters of `Value` (`get_str` and others) are library API. They are in `tests/mod.rs`, for the tests that read
  values with them.
- An argument cannot hold a zero byte. That case calls the function behind `-i`.
- Names that are not UTF-8 are only created on Linux, as in Blood.

## Verification

- Conformance: `heme-conformance htoml`. bconform has no suite for btoml.
- Unit tests: see the test map.
- 24,000 random documents (LF, CRLF, mixed, damaged and not UTF-8) with random paths, edits and format options
  gave the same output, message and exit code as `btoml`, as did 6,000 random command lines, files included.
- `tests/process.rs`: in-place edits, links, permissions, FIFOs and stdout errors.
- Not checked: execution on Linux.
