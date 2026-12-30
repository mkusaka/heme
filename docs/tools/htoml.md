# htoml

Port of `btoml` 0.2.0 (`apps/btoml`, `pkg/toml`): converts TOML 1.1 (or 1.0) to JSON, validates it, selects
values by path, and edits and formats documents without losing comments.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How btoml works

- Validation, JSON output and `--get` run in one pass over the text. Runs of `key = value` lines take fast
  paths that write JSON straight from the source; anything unusual falls back to an exact parser that owns all
  error messages.
- Edits and formatting use a lossless tree of byte spans. A single `--set` of an existing key skips even that
  and scans for the entry. Several edits are collected into one splice pass and replayed one by one if they
  interact.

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
- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).
- Temporary files have another name than in Blood: see [Names of temporary files](heme-rt.md#names-of-temporary-files-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/btoml/main.blood` | `main.rs`, `expanded/main.rs` |
| `pkg/toml/cst.blood` | `cst.rs` |
| `pkg/toml/edit.blood` | `edit.rs` |
| `pkg/toml/fmt.blood` | `fmt.rs` |
| `pkg/toml/json.blood` | `json.rs` |
| `pkg/toml/value.blood` | `value.rs` |
| `pkg/toml/edit/batch.blood` | `edit/batch.rs` |
| `pkg/toml/edit/containers.blood` | `edit/containers.rs` |
| `pkg/toml/edit/sections.blood` | `edit/sections.rs` |
| `pkg/toml/parse/core.blood` | `parse/core.rs` |
| `pkg/toml/parse/doc.blood` | `parse/doc.rs` |
| `pkg/toml/parse/string.blood` | `parse/string.rs` |
| `pkg/toml/parse/value.blood` | `parse/value.rs` |
| `pkg/toml/parse/core/document.blood` | `parse/core/document.rs` |
| `pkg/toml/parse/core/flat.blood` | `parse/core/flat.rs` |
| `pkg/toml/parse/doc/tree.blood` | `parse/doc/tree.rs` |
| `pkg/toml/parse/value/fast.blood` | `parse/value/fast.rs` |
| `pkg/toml/parse/value/scalar.blood` | `parse/value/scalar.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

## Hand edits

None.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/btoml/btoml_tests.blood` | 35 | `tests/btoml.rs` | 35 |
| `apps/btoml/cli_path_fidelity_tests.blood` | 2 | `tests/cli_path_fidelity.rs` | 2 |
| `pkg/toml/cst_path_tests.blood` | 2 | `tests/cst_path.rs` | 2 |
| `pkg/toml/edit_fmt_tests.blood` | 28 | `tests/edit_fmt.rs` | 28 |
| `pkg/toml/rules_tests.blood` | 15 | `tests/rules.rs` | 15 |
| `pkg/toml/toml_tests.blood` | 35 | `tests/toml.rs` | 35 |
| Total | 117 | | 117 |

`tests/process.rs` starts the program itself and is not from Blood.

## Earlier verification (Blood v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all of the test map pass.
- Conformance: `heme-conformance --live htoml`, 577 cases, compared with the Blood binary that runs beside it. No difference.
- 24,000 random documents with random paths, edits and format options, and 1,600,000 random numbers with a point or an exponent, gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 466 combinations of options and inputs, many of them with text that is not ASCII:
0.87 times the instructions and 0.91 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 1.20.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 6 workloads of `benchmarks/workloads/htoml.toml`: 0.63 to 0.75 times that of Blood.
