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

- `records.rs`: the same search for a rare byte with `memchr`, threads for inputs above 1 MiB, and ranking. With
  `--limit`, each thread drops hits as soon as they cannot be among the best.
- `query.rs`: the query syntax and all terms that are not fuzzy.
- `fuzzy.rs`: one alignment for all sizes. It keeps only the positions where a needle character occurs, and is
  generic over bytes and Unicode scalars.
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

## Verification

- Conformance: `heme-conformance hfzf`. bconform has no suite for bfzf.
- 16,500 random inputs and queries (Unicode, invalid UTF-8, CRLF, NUL separators, all options) gave the same
  lines, scores, order and highlighting as `bfzf`, as did 250 inputs around the length limits, 12 large inputs
  with several threads, and 4,000 random command lines.
- Unit tests compare the alignment with an exhaustive search.
- `tests/process.rs`: equal results for every thread count, closed descriptors and pipes.
- Not checked: execution on Linux.
