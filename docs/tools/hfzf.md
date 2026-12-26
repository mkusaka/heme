# hfzf

Port of `bfzf` 0.1.0 (`apps/bfzf`, `pkg/fuzzy`): a non-interactive fuzzy filter from standard input or a file to
standard output, with the extended query syntax of fzf.

## How bfzf works

- The input is searched for the rarest byte of the query, so most lines are never looked at. Lines shorter than
  64 bytes are matched with bit masks of two vector registers.
- The score of a fuzzy term is an optimal alignment (Gotoh) between the first and the last possible match. A
  needle above 256 bytes or a window above 4096 is matched greedily from two starts.
- Separate scalar, sparse, vector and Unicode versions of the alignment exist for different sizes.
- Inputs above 2 MiB are split between up to 8 workers.

## How hfzf works

- `plan.rs` picks the byte to skip to, and with several terms the one that probably finds the fewest lines. Only
  its hits are checked against the other terms.
- `fuzzy/scan.rs` loads 64 bytes at the start of a line. They often hold the whole line, its end and several lines
  behind it. `fuzzy/masks.rs` turns each needle byte into the set of its positions.
- `fuzzy/mod.rs` aligns lines of up to 128 bytes by visiting only the members of those sets. `fuzzy/dense.rs` aligns
  wider windows in rows of 16-bit lanes, `fuzzy/pair.rs` handles one and two bytes without rows, and
  `fuzzy/aligned.rs` handles units, lines past the limits, and long lines that are painted.
- `fuzzy/anchor.rs` finds terms that are not fuzzy. A search that takes too long goes on with a table.
- `records.rs` scans the whole text for terms at line edges and for substrings, splits inputs of 2 MiB and 65,536
  lines among threads, and keeps the best hits in a heap when there is a limit. Many hits with few different scores
  are put in order by counting.
- `tables.rs`: Unicode 18.0.0 case and category data, generated from the tables in the pinned Blood sources,
  because the tables in Rust's standard library belong to another version.

## Behavior worth knowing (same as bfzf)

- Scores are not those of fzf. Ties are broken by the shorter line, then by the input order.
- Without `-i` or `+i`, each term is case-sensitive only if it holds an upper-case letter.
- `'exact` terms are scored at their first occurrence, not at the best one.
- An empty query keeps every line in the input order.
- `\r` before a newline is ignored for matching but printed.
- All usage errors give the same message.

## Differences

- Shell completion functions are called `_hfzf_complete`. The runner rewrites the name before comparing.

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `fuzzy.blood`: `scan_32_64`, `scan_16_31`, `scan_cached_*`, `swar_mask16` | `fuzzy/masks.rs`, `Matcher::fill` | same | Lines below 16 bytes use one vector instead of two words |
| `fuzzy.blood`: needle cache (`nc_*`), `prepare_matchers` | `Needle` | replaced | A needle is prepared once and passed along, so there is nothing to look up |
| `fuzzy.blood`: `dp_masks_64`, `dp_masks_128`, `dp_score_sparse_64` | `Matcher::align`, `sweep` | same | One generic version for both sizes |
| `fuzzy.blood`: `dp_score_row_i16`, `fill_bonus_simd` | `fuzzy/dense.rs` | same | Eight lanes at a time instead of sixteen |
| `fuzzy.blood`: `score_single*`, `score_pair*` | `fuzzy/pair.rs` | same | |
| `fuzzy.blood`: `dp_positions` for lines above 128 bytes | `fuzzy/aligned.rs` | replaced | Only the hits, never whole rows. It runs only for lines that are printed in color |
| `fuzzy.blood`: `score_unicode_from`, `greedy` | `fuzzy/aligned.rs` | replaced | Only the hits, never whole rows. Speed not compared |
| `fuzzy.blood`: `scan_ascii_records` | `fuzzy/scan.rs` | same | |
| `fuzzy_query.blood`: anchors and KMP | `fuzzy/anchor.rs` | same | |
| `fuzzy_query.blood`: query syntax | `query.rs` | same | |
| `fuzzy_query.blood`: `rank_lines` | none | missing | Library API that `bfzf` does not call |
| `main.blood`: `compile_query` | `plan.rs` | same | |
| `main.blood`: `score_compiled`, `scan_*`, `collect_*`, `parallel_hits`, `bucket_order_mode` | `records.rs` | same | Counting places the hits themselves, not packed offsets |
| `main.blood`: `emit_*` | `output.rs` | same | |
| `main.blood`: arguments | `options.rs` | same | |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |

## Test map

All 65 tests are ported, each to a test with the name of the original.

| Blood test file | Tests | Rust test file | Ported | Not portable |
|---|---|---|---|---|
| `apps/bfzf/bfzf_tests.blood` | 42 | `src/tests/bfzf.rs` | 42 | 0 |
| `apps/bfzf/cli_path_fidelity_tests.blood` | 3 | `src/tests/cli_path_fidelity.rs` | 3 | 0 |
| `pkg/fuzzy/fuzzy_tests.blood` | 20 | `src/tests/fuzzy/*.rs` | 20 | 0 |

The seeded tests run with eight seeds, as with `blood test`. `src/tests/fuzzy.rs` has what they share: the
exhaustive searches and the plain models of scoring, anchors, ranking and scanning.

These checks inside ported tests have no counterpart, because they look at something that only Blood has:

- The sizes of the scratch buffers of `Matcher` and `m.found`. The test that nothing is allocated after the first
  use covers their purpose.
- `score_ascii_from` with an offset that is no hit, or that is not the first one. Here the offset is a promise
  of the caller, which the scan always keeps.
- The order in which `rank_lines` applies the terms. The result for 20,000 terms is checked.
- The packed form of the Unicode tables and its hash. The number of ranges and characters, their order and their
  edges are checked instead.
- The value that means "unreachable" in the 16-bit alignment. The largest and smallest possible score are checked.

## Verification

- Conformance: `heme-conformance hfzf`. bconform has no suite for bfzf.
- 16,500 random inputs and queries (Unicode, invalid UTF-8, CRLF, NUL separators, all options) gave the same
  lines, scores, order and highlighting as `bfzf`, as did 250 inputs around the length limits, 12 large inputs
  with several threads, and 4,000 random command lines.
- Unit tests compare the alignment with an exhaustive search.
- `tests/process.rs`: equal results for every thread count, closed descriptors and pipes.
- Not checked: execution on Linux.
