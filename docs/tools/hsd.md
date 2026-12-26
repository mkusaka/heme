# hsd

Port of `blood-sd` (`apps/blood-sd`, which uses `pkg/regex`). The reference is Blood v0.0.23.

## Blood's design

- FIND is matched against about ten special shapes (literal, case-insensitive literal, `^lit$`, one
  class, `(class)sep(class)`, ...), each with its own SIMD search. Other patterns use a flat DFA to
  find spans and a Pike VM for captures.
- Standard input and files over 256 KiB are processed in blocks of whole lines when the pattern
  cannot look across a newline. Otherwise the whole input is read.
- A file is edited through a sibling temporary: write, `fchmod` to the original's permission bits,
  sync, rename, sync the directory. A file without a match is not touched.
- Symlinks and special files are refused, except in a preview. Single threaded.

## Port map

"Same" means the same algorithm and structure in Rust.

| Blood (`apps/blood-sd`) | Heme (`src`) | State |
|---|---|---|
| `main.blood`: options | `cli.rs` | same, with Blood's clap-style messages |
| `main.blood`: runs, streams, file edits | `main.rs`, `stream.rs` | same; edits (1) |
| `compile.blood` | `compile.rs` | same |
| `replace.blood` | `replace.rs`, `buf.rs` | same |
| `literal.blood` | `literal.rs`, `needle.rs` | same; one search loop (2) |
| `class.blood` | `class.rs` | same |
| `pivot.blood`: pivot pairs | `pivot.rs` | same |
| `pivot.blood`: literal chains | `litchain.rs` | same |
| `regex.blood` | `regex.rs` | same |
| `preview.blood` | `preview.rs` | same |
| `std.simd` | [`heme-simd`](heme-simd.md), `simd.rs` | 64 bytes at a time (3) |
| `pkg/regex` | `heme-regex` | same |
| none | `entry.rs` | C entry point that keeps closed standard streams unusable |

1. Before the rename, the path must still be the inode that was opened. Blood checks this for files over
   256 KiB only.
2. Blood has separate loops for exact and case-insensitive needles, and for collecting, patching and
   writing. Here `Needle::walk` is the only one.
3. SSE2 has no byte shuffle, so in a default x86-64 build a class mask tests each range and deleting one byte works byte by
   byte.

## Behaviour kept from Blood

- `$` and empty patterns also match after the final newline.
- One invalid backslash escape in REPLACE leaves all backslashes in it literal.
- `--json` counts the replacements of a file even when it could not be written.
- Setuid bits are dropped and hard links are broken by an edit.

## Differences

- The temporary is called `.NAME.heme-tmp-PID-N`.
- After one file failed, Blood stops a following `-` after its first block and drops the rest. hsd
  rewrites the whole stream. Both exit with status 2.

## Test map

All 61 of Blood's tests are ported, one Rust test each, with the same inputs and expectations.

| Blood | Tests | Rust (`src/tests`) | Ported |
|---|---|---|---|
| `class_tests.blood` | 2 | `class.rs` | 2 |
| `cli_path_fidelity_tests.blood` | 1 | `cli_path_fidelity.rs` | 1 |
| `literal_tests.blood` | 12 | `literal.rs` | 12 |
| `pivot_tests.blood` | 3 | `pivot.rs` | 3 |
| `preview_tests.blood` | 1 | `preview.rs` | 1 |
| `regex_tests.blood` | 21 | `regex.rs` | 21 |
| `sd_tests.blood` | 15 | `sd.rs` | 15 |
| `stream_tests.blood` | 6 | `stream.rs` | 6 |

Parts of these tests that differ:

- The program is called `hsd`.
- Standard streams are in memory as in Blood, files are real ones. The device that Blood fakes in its file
  system is a FIFO.
- `patch_pivot_byte_in_place` takes a slice instead of a length, so Blood's check of a length past the end
  has no counterpart.
- The engines carry a prepared needle, so the tests do not pass its offsets and bytes around.

## Checks

- `conformance/cases/hsd.toml`: 476 cases for the command line, dialect, templates, flags, bytes,
  edges, file edits and previews, without a known divergence.
- `crates/heme-sd/tests/cli.rs`: permissions, links, special files, failed writes, long names,
  pipes, and agreement between streamed, in-place and single-block results.
- Random patterns, templates and inputs were compared with `blood-sd` during development.

## Performance

CPU time and peak memory with `benchmarks/run.py`, ten runs on a loaded Apple M-series Mac, 600,000 lines.

| Workload | `blood-sd` | `hsd` |
|---|---|---|
| `no-match` | 10.3 ms, 3 MiB | 8.1 ms, 2 MiB |
| `literal-in-place` | 20.4 ms, 3 MiB | 15.3 ms, 2 MiB |
| `captures-in-place` (pivot byte) | 13.9 ms, 3 MiB | 13.3 ms, 2 MiB |
| `captures-in-place-general` (Pike VM) | 837 ms, 4 MiB | 760 ms, 3 MiB |
| `preview` | 11.2 ms, 31 MiB | 10.7 ms, 30 MiB |
| `preview-many-files-rss` (ten files, character class) | 610 ms, 370 MiB | 530 ms, 258 MiB |
| `preview-many-files-captures-rss` (ten files, captures) | 553 ms, 145 MiB | 515 ms, 126 MiB |

`captures-in-place-general` spends its time in the Pike VM of `heme-regex`, as Blood does.
Candidate for later work: at commit `8a8676a`, on `regex-automata`, hsd took 153 ms of CPU for the same
replacement (release build, same log on standard input, same machine under load, least user plus system time
of five runs; `blood-sd` took 825 ms and the current hsd 755 ms in that setup).

A preview keeps its memory from one file to the next: the input and the diff, as in Blood, and also the matches and the
parts of a hunk. On macOS the pages of a large vector that grew in place are not used again after it is freed, so new
vectors for every file took 924 MiB in `preview-many-files-rss`. With the memory reused, `heme-alloc` is not needed.
