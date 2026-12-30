# hfzf

Port of `bfzf` 0.1.0 (`apps/bfzf`, `pkg/fuzzy`): a non-interactive fuzzy filter from standard input or a file to
standard output, with the extended query syntax of fzf.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How bfzf works

- The input is searched for the rarest byte of the query, so most lines are never looked at. Lines shorter than
  64 bytes are matched with bit masks of two vector registers.
- The score of a fuzzy term is an optimal alignment (Gotoh) between the first and the last possible match. A
  needle above 256 bytes or a window above 4096 is matched greedily from two starts.
- Separate scalar, sparse, vector and Unicode versions of the alignment exist for different sizes.
- Inputs above 2 MiB are split between up to 8 workers.

## Behavior worth knowing (same as bfzf)

- Scores are not those of fzf. Ties are broken by the shorter line, then by the input order.
- Without `-i` or `+i`, each term is case-sensitive only if it holds an upper-case letter.
- `'exact` terms are scored at their first occurrence, not at the best one.
- An empty query keeps every line in the input order.
- `\r` before a newline is ignored for matching but printed.
- All usage errors give the same message.

## Differences

- Shell completion functions are called `_hfzf_complete`. The runner rewrites the name before comparing.
- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/bfzf/main.blood` | `main.rs`, `expanded/main.rs` |
| `pkg/fuzzy/fuzzy.blood` | `fuzzy.rs` |
| `pkg/fuzzy/fuzzy_query.blood` | `fuzzy_query.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

## Hand edits

| Where | Edit | Reason |
|---|---|---|
| `main.rs`: parallel bucket ordering | Push `run.as_slice()` | The list holds borrowed slices, not references to vectors |
| `fuzzy.rs`: the two rows of the alignment for wide windows | One `if` gives both rows, instead of one `if` for each | Rust has to see in one step that they are two buffers |
| `fuzzy.rs`: `score_unicode_from` | Each round of the alignment picks its two rows once, cut to `wlim`, instead of for every column | Blood drops the bounds checks of these loops for `wlim`. Without the edit Rust keeps more of them, and a search for text that is not ASCII takes 1.13 times the instructions of Blood instead of 1.06 |

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bfzf/bfzf_tests.blood` | 42 | `tests/bfzf.rs` | 42 |
| `apps/bfzf/cli_path_fidelity_tests.blood` | 3 | `tests/cli_path_fidelity.rs` | 3 |
| `apps/bfzf/parallel_tests.blood` | 5 | `tests/parallel.rs` | 5 |
| `pkg/fuzzy/fuzzy_anchor_tests.blood` | 9 | `tests/fuzzy_anchor.rs` | 9 |
| `pkg/fuzzy/fuzzy_match_tests.blood` | 15 | `tests/fuzzy_match.rs` | 15 |
| `pkg/fuzzy/fuzzy_query_tests.blood` | 6 | `tests/fuzzy_query.rs` | 6 |
| `pkg/fuzzy/fuzzy_rank_tests.blood` | 9 | `tests/fuzzy_rank.rs` | 9 |
| `pkg/fuzzy/fuzzy_score_tests.blood` | 12 | `tests/fuzzy_score.rs` | 12 |
| `pkg/fuzzy/fuzzy_tests.blood` | 7 | `tests/fuzzy.rs` | 7 |
| Total | 108 | | 108 |

`tests/process.rs` starts the program itself and is not from Blood.

## Earlier verification (Blood v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all of the test map pass.
- Conformance: `heme-conformance --live hfzf`, 300 cases, compared with the Blood binary that runs beside it. No difference.
- 24,000 random inputs and queries gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 362 combinations of options and inputs, many of them with text that is not ASCII:
0.86 times the instructions and 0.95 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 1.00.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 4 workloads of `benchmarks/workloads/hfzf.toml`: 0.89 to 1.04 times that of Blood.
