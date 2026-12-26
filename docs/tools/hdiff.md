# hdiff

Port of Blood `bdiff` 0.2.3 (`apps/bdiff`, `pkg/diff`): differences between files and directories in seven
formats, and `--apply` for unified patches.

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

## How hdiff works

- `content.rs` compares regular files from both ends in 64 KiB chunks. Files of equal size from 128 MiB on are
  checked by up to four workers when their first MiB and their last chunk are equal. A small changed middle is read
  again with some text around it; otherwise the files are mapped.
- `fold.rs`: with white-space or case options, one pass without copies tells whether the texts are equal. Only a
  difference leads to folded copies, which give the script but never the output.
- `lines.rs` finds line starts and equal edges, 128 bytes at a time. `compare.rs` cuts off the equal ends before
  indexing, keeps twice the context, and groups edits into hunks.
- `script/` follows the same order of searches with the same limits, because the choice between equally small
  scripts is visible in the output. `sync.rs` is the local walk, `sparse.rs` Myers with a trace, `classes.rs` the
  table of lines and the filter, `search.rs` anchors, histogram and bidirectional search, and `mod.rs` sliding and
  merging.
- `rows.rs` writes lines in pieces of 256 KiB, also within a very long line.
- SIGPIPE keeps its inherited disposition, so a closed reader ends the process like diff.

## Behavior worth knowing (same as bdiff)

- Different binary files exit with 1, where GNU diff uses 2.
- `--stat` counts visible changes only.
- `--completions=SHELL` prints the help page. There is no completion script.

## Differences

- On macOS, failing to create a file with a non-UTF-8 name reports "Illegal byte sequence"; Blood prints
  "Unknown error: 92".

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `bdiff/read.blood` | `content.rs`, `fold.rs` (`same_lines`) | same | |
| `bdiff/brief.blood` | `content.rs`: `same_streams` | same | |
| `bdiff/format.blood`, `diff/render.blood` | `render.rs`, `rows.rs` | same | |
| `bdiff/side.blood` | `columns.rs` | same | Rows of plain lines go into reserved memory, a block at a time. Lines up to 32 bytes are checked with one masked load instead of two of 16 bytes or a loop |
| `bdiff/directory.blood`, `file.blood`, `title.blood` | `files.rs` | same | |
| `bdiff/options.blood`, `main.blood` | `options.rs`, `main.rs` | same | |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |
| `diff/lines.blood` | `lines.rs`, `simd.rs` | same | On [`heme-simd`](heme-simd.md) |
| `diff/compare.blood` | `compare.rs`, `fold.rs` | same | |
| `diff/classes.blood` | `script/classes.rs` | same | |
| `diff/align.blood` | `script/mod.rs`, `script/sync.rs` | same | |
| `diff/sparse.blood` | `script/sparse.rs` | same | |
| `diff/frontier.blood` | `script/search.rs` | same | Without the `Bounded` search, which only the editor API uses |
| `diff/patch.blood` | `patch.rs` | same | |
| `diff/diff.blood` | `script/mod.rs` (`merge`) | out of scope in part | `diff_lines` and its patience anchors belong to the editor API. `bdiff` does not call them |
| `diff/merge3.blood`, `jsdiff.blood`, `edit_match.blood`, `differ.blood`, `ffi.blood` | none | out of scope | Library API that `bdiff` does not reach |
| `bdiff/read.blood`: `trusted_len` | `trusted_len` | replaced | On Linux a file without allocated blocks is read as a stream instead of checked with `fstatfs` |

## Test map

63 of Blood's 163 tests are ported, one for one, in `src/tests/`. "Out of scope" means API of `pkg/diff` that `bdiff` never
reaches: heme ports what the command uses.

| Blood test file | Tests | Rust file | Ported | Out of scope |
|---|---|---|---|---|
| `apps/bdiff/bdiff_tests.blood` | 28 | `tests/bdiff.rs` | 28 | |
| `pkg/diff/compare_tests.blood` | 14 | `tests/compare.rs` | 14 | |
| `pkg/diff/patch_tests.blood` | 11 | `tests/patch.rs` | 2 | 9: `patch_rows`, an iterator over patch lines |
| `pkg/diff/diff_tests.blood` | 25 | `tests/diff.rs` | 17 | 8: see below |
| `pkg/diff/differ_tests.blood` | 5 | `tests/differ.rs` | 2 | 3: reuse of a `Differ` |
| `pkg/diff/merge3_tests.blood` | 32 | | 0 | 32: three-way merge |
| `pkg/diff/ffi_tests.blood` | 48 | | 0 | 48: `jsdiff`, `edit_match` and the C interface |
| Total | 163 | | 63 | 100 |

Out of scope in `diff_tests.blood`:

- forged hash collisions; anchor hash table: the stored line hashes and `find_anchors` of `diff_lines`
- Differ and ABI fast paths; merge_lines_3way; edit_match (three tests with `find_normalized`): library API that `bdiff`
  does not call
- std unsigned isqrt: a function of Blood's standard library

Parts of ported tests that are left out or differ:

- `diff_lines` is not in hdiff. Tests that use it as a driver run the same input and checks through the comparison that
  hdiff prints. One count (a single match among 2,500 equal lines) holds with `-d` only, as in `bdiff`.
- hdiff does not say which patch line it refuses, so line numbers of errors are not checked.
- The one-byte drain is checked on the lines of a hunk. hdiff has no writer for hunks that stops at any byte.
- Windows path rules, `js_exact`, `sparse_within`, `same_without_cr` for bare carriage returns, and misuse guards of the
  dictionary have no counterpart.
- `is_binary` is checked with the 4 KiB of `bdiff`, not the 8 KiB of the package.
- Seeded tests use fixed seeds and another tape, so their inputs have the same shapes but other values. Fixtures made with
  `std.rand` are the same.
- Three tests (`/proc`, names and links that are not UTF-8) do something on Linux only, as upstream.

## Verification

- Conformance: `heme-conformance hdiff`, including all 92 cases of bconform's bdiff suite, compared with bdiff's
  output instead of GNU diff's.
- 9,500 random pairs of files (small, repetitive, mostly unique and rewritten, all formats and options) with
  intact and damaged patches for `--apply`, and 2,500 random command lines over random directory trees, gave the
  same output as `bdiff`.
- Breaking the code on purpose in eleven places: the ported tests notice seven, existing conformance cases an eighth, and
  two cases named "added search" the ninth and tenth. The last place is a guard in `clamp_edges` that the command cannot
  reach, because the equal lines at both ends of two texts never overlap.
- Miri passes on the writer of `-y`.
- `tests/process.rs`: header times, links, FIFOs, loops, permissions, SIGPIPE, and a round trip of random files
  through `--apply` that also checks that `-d` is never larger.
- Not checked: execution on Linux.
