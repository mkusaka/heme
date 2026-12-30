# hdiff

Port of Blood `bdiff` 0.2.3 (`apps/bdiff`, `pkg/diff`): differences between files and directories in seven
formats, and `--apply` for unified patches.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How bdiff works

- Regular files are compared from both ends in 64 KiB chunks, so only the changed middle is indexed. Very large
  files of equal size are checked for identity in parallel.
- The middle is walked along equal lines. After each change a small window is searched for the place where both
  sides agree again; if that drops too many lines, the whole range goes to the full search.
- The full search turns lines into class ids, drops lines without a match and frequent lines inside changed
  blocks, anchors on lines that are unique on both sides, then on the rarest lines (histogram), and finishes with
  Myers' bidirectional search in linear space. `-d` skips the heuristics.
- Changed runs then slide over identical neighbors, as in GNU diff.
- `--apply` checks every context and deleted line byte for byte and writes nothing when one does not fit.

## Behavior worth knowing (same as bdiff)

- Different binary files exit with 1, where GNU diff uses 2.
- `--stat` counts visible changes only.
- `--completions=SHELL` prints the help page. There is no completion script.

## Differences

- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/bdiff/brief.blood` | `brief.rs` |
| `apps/bdiff/directory.blood` | `directory.rs` |
| `apps/bdiff/file.blood` | `file.rs` |
| `apps/bdiff/format.blood` | `format.rs` |
| `apps/bdiff/main.blood` | `main.rs` |
| `apps/bdiff/options.blood` | `options.rs`, `expanded/options.rs` |
| `apps/bdiff/patch.blood` | `patch.rs` |
| `apps/bdiff/read.blood` | `read.rs` |
| `apps/bdiff/side.blood` | `side.rs` |
| `apps/bdiff/title.blood` | `title.rs` |
| `pkg/diff/align.blood` | `align.rs` |
| `pkg/diff/classes.blood` | `classes.rs` |
| `pkg/diff/compare.blood` | `compare.rs` |
| `pkg/diff/diff.blood` | `diff.rs` |
| `pkg/diff/differ.blood` | `differ.rs` |
| `pkg/diff/edit_match.blood` | `edit_match.rs` |
| `pkg/diff/ffi.blood` | `ffi.rs` |
| `pkg/diff/frontier.blood` | `frontier.rs` |
| `pkg/diff/jsdiff.blood` | `jsdiff.rs` |
| `pkg/diff/lines.blood` | `lines.rs` |
| `pkg/diff/merge3.blood` | `merge3.rs` |
| `pkg/diff/patch.blood` | `patch.rs` |
| `pkg/diff/render.blood` | `render.rs` |
| `pkg/diff/sparse.blood` | `sparse.rs` |
| `pkg/diff/edit_match/align.blood` | `edit_match/align.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

The functions that Blood exports to C (`@export` in `ffi.blood`) are left out, since no tool here uses them. The functions behind them are translated.

Two tests of `pkg/diff` have `@budget(max_buffer_copies = ..)`. Blood counts the copies that its shared buffers make behind a program's back. A `Vec` never copies itself, so there is nothing to count here, and those tests pass without that limit. The limits on allocations and steps are checked.

## Hand edits

`edits/hdiff.patch` converts an `Errno` into the test's error type and gives the redirected filesystem an owned path.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bdiff/bdiff_tests.blood` | 34 | `tests/bdiff.rs` | 34 |
| `apps/bdiff/side_tests.blood` | 2 | `tests/side.rs` | 2 |
| `pkg/diff/compare_tests.blood` | 14 | `tests/compare.rs` | 14 |
| `pkg/diff/diff_tests.blood` | 25 | `tests/diff.rs` | 25 |
| `pkg/diff/differ_tests.blood` | 5 | `tests/differ.rs` | 5 |
| `pkg/diff/ffi_tests.blood` | 48 | `tests/ffi.rs` | 43 |
| `pkg/diff/merge3_slide_tests.blood` | 9 | `tests/merge3_slide.rs` | 9 |
| `pkg/diff/merge3_tests.blood` | 33 | `tests/merge3.rs` | 33 |
| `pkg/diff/patch_crlf_tests.blood` | 2 | `tests/patch_crlf.rs` | 2 |
| `pkg/diff/patch_tests.blood` | 12 | `tests/patch.rs` | 12 |
| Total | 184 | | 179 |

Left out, because they call the functions for C:

- `ffi_tests.blood`: reusable ABI owns the base and keeps both writers allocation free across 50 revisions
- `ffi_tests.blood`: reusable ABI validates generations and flags, sizes output and caps every write
- `ffi_tests.blood`: reusable ABI keeps the largest workspace for a 50-edit walk on one base
- `ffi_tests.blood`: reusable jsdiff scratch resets after a dense search and a leased handle rejects reentry
- `ffi_tests.blood`: jsdiff budget fallback reuses its anchors and class scratch across rewrites

`tests/process.rs` starts the program itself and is not from Blood.

## Earlier verification (Blood v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all of the test map pass.
- Conformance: `heme-conformance --live hdiff`, 314 cases, compared with the Blood binary that runs beside it. No difference.
- 24,000 random pairs of files and command lines, with damaged patches gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 296 combinations of options and inputs, many of them with text that is not ASCII:
0.94 times the instructions and 0.97 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 1.10.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 4 workloads of `benchmarks/workloads/hdiff.toml`: 0.74 to 1.01 times that of Blood.
