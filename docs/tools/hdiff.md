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

- `script/` follows the same order of searches with the same limits, because the choice between equally small
  scripts is visible in the output. `sync.rs` is the local walk, `sparse.rs` Myers with a trace, `classes.rs` the
  ids and the filter, `search.rs` anchors, histogram and bidirectional search, and `mod.rs` sliding and merging.
- `compare.rs` cuts off the equal ends before indexing, keeps twice the context, and groups edits into hunks.
- Files of 128 KiB or more are mapped, others are read. `-q` without ignore options compares streams and stops at
  the first difference.
- White-space and case options compare normalized copies; output always shows the original lines.
- SIGPIPE keeps its inherited disposition, so a closed reader ends the process like diff.

## Behavior worth knowing (same as bdiff)

- Different binary files exit with 1, where GNU diff uses 2.
- `--stat` counts visible changes only.
- `--completions=SHELL` prints the help page. There is no completion script.

## Differences

- Files of equal size are not checked in parallel. The output is the same.
- On macOS, failing to create a file with a non-UTF-8 name reports "Illegal byte sequence"; Blood prints
  "Unknown error: 92".

## Verification

- Conformance: `heme-conformance hdiff`, including all 92 cases of bconform's bdiff suite, compared with bdiff's
  output instead of GNU diff's.
- 9,500 random pairs of files (small, repetitive, mostly unique and rewritten, all formats and options) with
  intact and damaged patches for `--apply`, and 2,500 random command lines over random directory trees, gave the
  same output as `bdiff`.
- `tests/process.rs`: header times, links, FIFOs, loops, permissions, SIGPIPE, and a round trip of random files
  through `--apply` that also checks that `-d` is never larger.
- Not checked: execution on Linux.
