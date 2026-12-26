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

- `parse.rs`: one recursive descent parser for everything, with tables in an arena. With `--check` it keeps the
  keys but not the values. Text is borrowed from the input unless it holds escapes.
- `lex.rs`: strings, numbers and dates, with all their error messages.
- `cst.rs`: the lossless view, built only from documents that `parse.rs` accepted, so it cannot fail.
- `edit/`: an edit is a list of replaced byte ranges. Edits run strictly in order, and the document is checked
  again after each one.
- `fmt.rs`: one printer for all documents.
- `save.rs`: atomic replacement through a synced temporary file in the same directory.

## Behavior worth knowing (same as btoml)

- Exit code 1 means a missing key, a file that needs formatting, or invalid TOML with `--tagged`. Other errors
  give 2.
- A time without seconds (TOML 1.1) gets `:00` in JSON.
- Infinities and NaN are strings in plain JSON. `1e400` is accepted and becomes `"inf"`.
- `a.0` and `a[0]` both index arrays, but only `a[-1]` counts from the end, and `a.0` also names a key.
- `-i` follows links and keeps the permission bits. `-o` replaces a link, and creates new files with mode 0600.
- `--set` and `--del` apply in the order given, but malformed paths are reported by option: first all `--set`,
  then `--set-str`, then `--del`.

## Differences

- Shell completion functions are called `_htoml_complete`. The runner rewrites the name before comparing.
- Temporary files are called `.NAME.heme-tmp-PID-N`.
- There are no single-purpose fast paths, so htoml uses more CPU time and memory than btoml on large files.

## Verification

- Conformance: `heme-conformance htoml`. bconform has no suite for btoml.
- 24,000 random documents (LF, CRLF, mixed, damaged and not UTF-8) with random paths, edits and format options
  gave the same output, message and exit code as `btoml`, as did 6,000 random command lines, files included.
- `tests/process.rs`: in-place edits, links, permissions, FIFOs and stdout errors.
- Not checked: execution on Linux.
