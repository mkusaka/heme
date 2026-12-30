# hsed

Port of `bsed` (`apps/bsed`, which uses `pkg/regex`) at the pinned commit, translated by `blood2rs`. The reference is
Blood v0.0.28, which itself targets `LC_ALL=C` GNU sed 4.9. Only `Cargo.toml`, the head of `src/lib.rs`, and `src/bin.rs`
are written by hand. Each file of Blood is the Rust file of the same name.

## Blood's design

- All `-e` and `-f` sources become one script. Each source except the last ends on its own line, and
  text or a regex may not run across that boundary.
- Ten whole-buffer "fast plans" cover common scripts (literal chains, `y`, `/re/d`, line slices, one
  `s`, pair joins, ...). Everything else runs on an instruction VM with pattern and hold space.
- Regexes match bytes. A pattern is translated to `pkg/regex` syntax and picks the cheapest engine: a
  literal search, a bare anchor, a class table, a pivot byte, a DFA, or a backtracking PCRE engine
  for backreferences. The DFA gives POSIX leftmost-longest spans; captures come from a Pike VM.
- Single threaded. Input is read in 256 KiB blocks. SIMD is used for byte searches.
- `-i` writes a sibling temporary (mode 0600, then the original's mode), syncs it, renames it, and
  syncs the directory.

## Behaviour kept from Blood

- `D` restarts the script without printing queued `a`/`r` text first.
- `q` on an unterminated last line adds the newline.
- With backreferences the match is chosen in PCRE priority order, not leftmost-longest, and a
  quantifier after `\<` or `\>` binds to half of the assertion only.
- A runtime error discards output that was still buffered.
- `-i` replaces a symlink with a regular file and breaks hard links. Setuid bits are dropped.
- `--debug`, `--follow-symlinks`, `--sandbox` and `-b` are unknown options.

## Differences

- The program calls itself `hsed`.
- The simulated file system of Blood's tests is translated too, so the tests do not touch real files where Blood's do not.
- Closed standard streams: see "Closed standard streams" in `heme-rt.md`.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bsed/bracket_class_tests.blood` | 3 | `tests/bracket_class.rs` | 3 |
| `apps/bsed/bsed_tests.blood` | 48 | `tests/bsed.rs` | 48 |
| `apps/bsed/gnu_compat_tests.blood` | 3 | `tests/gnu_compat.rs` | 3 |
| `apps/bsed/parser_tests.blood` | 1 | `tests/parser.rs` | 1 |
| `apps/bsed/posix_tests.blood` | 6 | `tests/posix.rs` | 6 |
| `apps/bsed/raw_filename_tests.blood` | 2 | `tests/raw_filename.rs` | 2 |
| Total | 63 | | 63 |

The test patch preserves octal escapes in raw strings and reads two counters through their lock guards.

## Earlier checks (Blood v0.0.25)

- `conformance/cases/hsed.toml`: 898 of 898 cases agree with the recorded answers and with `bsed` run beside it (macOS ARM64).
- `tests/cli.rs`: pipes, permissions, links, failures, and inputs larger than one block. 11 tests, from the first port.
- Random scripts, options and inputs, and random regular expressions, against `bsed` with the release build: 13,000 runs, 0 differences in the output,
  the status, or the files. 6 of them end in neither program and say nothing.

How the translation was compared with Blood, on macOS ARM64. Every line gives what was compared and what was not.

| Check | Compared | Not compared |
| --- | --- | --- |
| Intermediate code (LLVM IR of Blood, MIR of Rust): calls, constants, widths, checks for overflow and bounds | 337 functions, 0 differences | `main`, read by hand |
| The same: arguments of calls | 900 calls, 0 differences | the value of 1,141 of 2,333 arguments is not known there |
| Source against source: names and numbers in each argument of each call (`args.py`) | 2,062 of 2,588 calls, 0 differences | 526: 394 have at most one argument, 132 were read by hand or have arguments that cannot be exchanged |
| Source against source: conditions (`conds.py`) | 338 functions, 0 differences | 0 |
| SIMD operations, value by value with Blood | 14 kinds | x86-64 is only read, not run |

In a copy with two arguments exchanged, `args.py` noticed 200 of 200. In 39 functions of both crates the
number of single operations differs; each was read, and each has a reason in how Blood or Rust puts a library call in place.

## Performance

476 combinations of options, scripts and inputs against `bsed`, five runs each on a loaded Apple M-series Mac (load about 326), with the release profile of this
repository. Every output was the same. Instructions do not depend on the load as much as time does; the times are not publishable.

| `hsed` / `bsed` | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.91 | 0.91 | 1.31 |
| Peak memory | 0.90 | 0.89 | 1.35 |

7 combinations need more than 1.10 times the instructions, and 1 more than 1.20 times the memory (`long s longer`, 7.7 against 10.4 MiB). The reasons are only partly known:
starting takes about a million instructions more, which stands out in the short ones, and some bounds are checked twice. The next versions of the translator work on both.

| Combination | Instructions, `hsed` / `bsed` | Millions of instructions of `bsed` |
| --- | --- | --- |
| `tiny s alt` | 1.31 | 180 |
| `tiny s bound` | 1.30 | 184 |
| `tiny s chain icase` | 1.21 | 442 |
| `long trim both` | 1.17 | 204 |
| `short trim both` | 1.13 | 470 |
| `pad trim` | 1.13 | 504 |
| `wide trim both` | 1.11 | 419 |

Input that is almost only non-ASCII text was not measured with this version. `hsd`, which shares the engine, needed up to 1.22 times the instructions of
Blood there.

The first port was faster than Blood on three of these workloads, because it had other algorithms there: `filter` 0.12,
`general-path` 0.60, and `regex-captures-general` 0.19 times Blood's instructions. The translation gives that up on
purpose. These are candidates for improvement after the translation; the first port is at the tag `before-conversion`.
