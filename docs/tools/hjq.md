# hjq

Port of `bjq` (`apps/bjq`, which uses `pkg/regex` and `std/cli`) at the pinned commit, translated by `blood2rs`. The reference is
Blood v0.0.28, which itself targets jq 1.8. Only `Cargo.toml`, the head of `src/root.rs`, and `src/bin.rs` are written by hand,
and the places under "Hand edits". Each file of Blood is the Rust file of the same name: `eval/owned.blood` is `src/eval/owned.rs`, and `cli_tests.blood`
is `src/tests/cli.rs`. `src/expanded` holds what Blood's `@cli.Command` and `@Name` write.

## Blood's design

- A filter is parsed into one list of nodes, checked, and turned into plans where it can be.
- Many queries never build values. `fast/` scans the text of each document: paths, tests on fields, projections, lengths, and printing in another
  layout. What a plan does not take falls back to the evaluator, which is the same for all queries.
- The evaluator has several forms: one that counts results, one that writes into a list, one that takes its input over (`owned`), and one that stops after a number of results.
- A value is a `null`, a boolean, a number with its text, a string, a list, or an object with separate lists of keys and values. Numbers keep the text they were written with.
- Input is read in blocks and cut into documents by a scanner that remembers its state, so a document can be cut anywhere.
- Single threaded. Iterative clone and drop for nested `Value` buffers now come from compiler glue in Blood and the generated `heme_rt::deep` implementations in Rust.
- `strptime` uses Blood's portable C-locale parser, including UTC epoch seconds, week and day-of-year calculations, and embedded NUL handling.

## Behaviour kept from Blood

- How deep functions may call each other depends on the stack: see "Depth of calls".
- `@csv` and `@html` escape embedded NUL as `\0`, including under `--raw-output0`.
- Bare Unicode script properties match the script itself, not its extensions. `cbrt` uses Blood's standard math function rather than the former jq-specific approximation.
- The display of a syntax error cuts the filter at a fixed number of bytes. Where that is inside a character, both programs stop with status 101. The text of the stop differs.
- The line number in an error (`at <stdin>:1`) depends on how much of a pipe arrived at once.
- `-R`, `--stream`, and filters that ask for `input_line_number` write their results only when the input ends or the output buffer is full. Other filters write after each document.
  The first port wrote after each line in all of these.
- The time of `walk` grows with the square of the depth: 8,000 levels take `bjq` 12 s and `hjq` 8 s on a loaded Mac. The first port needed 0.01 s.
- `JQ_COLORS` is ignored, and `--help` has Blood's text.

## Depth of calls

A function may call itself 177 levels deep on macOS and 4,095 on Linux, as in `bjq`: `def f($n): if $n <= 0 then 0 else 1 + f($n - 1) end; 0 | f(177)` works and
`f(178)` does not. With the first call that is 178 and 4,096 calls. A call with a filter as its argument counts twice, for the filter runs one level deeper.

One level more ends the program with status 5 and

```
jq: error (at <unknown>): recursion limit exceeded
```

`try ... catch` can catch it. The limit is the size of the stack less 1 MiB, divided by the 40 KiB that Blood reckons for a level, and never above 4,096. On Linux the program first asks
for a stack of 256 MiB, which the system lets grow; `ulimit -Hs` can keep it smaller. macOS fixes the stack of the main thread at 8 MiB when a program starts.

The first port by hand allowed 4,096 calls on every system. This one follows Blood, so filters between the two limits work on Linux and stop on macOS.

`bjq` itself can run out of its stack before it reaches the limit, and crashes then. `hjq` ends with the message above. One of 9,015 random filters on macOS showed it, with `recurse(.[0:2];.[])` inside of `join`.

## Differences

- The program calls itself `hjq`, and `--build-configuration` says `hjq: Rust native`.
- Closed standard streams give the same errors as in `bjq` for `.`, `/dev/stdin`, `/dev/fd/0`, and closed output (macOS). What can differ by design is under "Closed standard streams" in `heme-rt.md`.
- A program that stops on an internal error names the Rust source, not the one of Blood.

## Hand edits

`scripts/blood2rs/edits.py apply hjq` applies `edits/hjq.patch` after translation.

| File | Places | Why |
| --- | --- | --- |
| `eval/owned.rs`, `paths/assign.rs` | 5, and 2 parameters | The borrow checker does not see that these ways end in a `return`, because a deferred action comes in between. The value is taken with `mem::replace` |
| `paths/edit.rs` | 3 | As above, for the node that a loop works on |
| `value/tree.rs`: `has_depth_at_least` | 1 | The loop is a function of its own and looks at each item before it calls itself. Visits and recursion are those of Blood; a leaf no longer costs a call |
| `eval/binary.rs`, `paths/assign.rs` | 2 | A loan gets a name first, so that the formatter leaves the reason of the `unsafe` in front of it |
| `fast/stream/identity.rs`, `tests/language.rs` | 2 | `allow(unreachable_code)` on two functions: Blood has a statement behind an endless loop and behind a panic, too |
| `tests/language.rs` | 2 | Two tests with deep calls run on a thread with 256 MiB. Blood runs tests on the main thread, whose stack the program lets grow; Rust runs each on a thread with 2 MiB |
| `main.rs`, `tests/cli.rs` | 2 | "Rust native" in the place of "Blood native" |
| `root.rs` | 1 | Allows three lints about spelling: `x != x` for NaN, constants with all digits, `while true` |
| `heme-cli`: `BytesValue` | 3 | `Bytes` and a list of numbers are one type in Rust |

The memory comes from `heme_alloc::SmallHeap` (see `heme-alloc.md`): with the system's allocator 261 of 714 combinations needed more than 1.10 times the
instructions of `bjq`, with it 23 did, before the changes to the translator.

## Test map

| Upstream | Rust (`src/tests`) | Tests |
| --- | --- | --- |
| `builtins_tests.blood` | `builtins.rs` | 30 |
| `cli_path_fidelity_tests.blood` | `cli_path_fidelity.rs` | 1 |
| `cli_tests.blood` | `cli.rs` | 31 |
| `engine_tests.blood` | `engine.rs` | 48 |
| `execution_tests.blood` | `execution.rs` | 27 |
| `fast_array_whole_tests.blood` | `fast_array_whole.rs` | 7 |
| `language_tests.blood` | `language.rs` | 50 |
| `path_generator_tests.blood` | `path_generator.rs` | 8 |
| `path_tests.blood` | `path.rs` | 20 |
| `perf_mode_b_tests.blood` | `perf_mode_b.rs` | 11 |
| `read_origin_tests.blood` | `read_origin.rs` | 12 |
| `stdlib_tests.blood` | `stdlib.rs` | 27 |
| `strptime_tests.blood` | `strptime.rs` | 13 |
| `test_support_tests.blood` | `test_support.rs` | helpers |
| `scalar_eval_tests.blood` | `scalar_eval.rs` | 1 |
| `projection_owned_modules_tests.blood` | `projection_owned_modules.rs` | 11 |
| `add_fold_tests.blood` | `add_fold.rs` | 9 |

306 upstream tests map to 306 Rust tests. Both limits of `@budget` (allocations and steps) are checked. No test has a seed.

## v0.0.28 verification

`gen.py hjq` reported zero messages. `edits.py check hjq` compared 79 files with no differing lines. `cargo fmt -p heme-jq --check` passed.
`cargo check -p heme-jq --all-targets` and `cargo nextest run -p heme-jq` were blocked during the shared `heme-regex` update by errors in `teddy.rs` and `ucd/scripts.rs`. The v0.0.28 tests have not yet run.

## Earlier checks (before v0.0.28)

The same on Linux x86-64, Linux ARM64, and macOS ARM64 unless a line says otherwise.

| Check | Result |
| --- | --- |
| Upstream tests | 246 of 246; on Linux x86-64 also in a build for x86-64-v3 |
| `conformance/cases/hjq.toml`, with `bjq` run beside it | 1,862 of 1,862. It holds bconform's 233 `bjq` cases, every table of Blood's own tests, and cases for each option, module lookup, malformed input, invalid UTF-8, and time zones |
| `tests/process.rs`, `tests/fast_paths.rs`, from the first port: pipes, signals, terminals, closed descriptors, streaming, deep values, and the fast plans against the evaluator | 17 of 17, one more on Linux. Three were changed to what Blood does: the depth of calls, the queries that wait for the end of the input, and a smaller depth for `walk` |
| Where nested calls end, with `bjq` beside it | the same: 177 on macOS, 4,095 on Linux |
| Random comparisons with `bjq`: filters, inputs with options, queries that take the fast plans, regular expressions, numbers, dates, formats | 748,988 on Linux x86-64; 561,085 on Linux ARM64; 178,200 on macOS. No difference |
| Mathematical functions on edge values, both zeros, NaN, and the whole range, digits and signs | 40,798 on Linux x86-64; 39,481 on Linux ARM64; 6,561 on macOS. No difference. Each filter holds 60 numbers |
| Bytes that are not UTF-8 by every way in, on a build with debug assertions, which checks every text again | 364,855 on Linux x86-64; 250,486 on Linux ARM64; 19,127 on macOS. No difference, and no text failed its second check |
| What the translator throws away (`reads.py`) | 2,104 items of `hjq` and 1,406 of `heme-cli`, nothing without a reason |
| Numbers whose type Rust chose by itself (`numfb.py`) | 16 lines of the translation, each a float or a declared `u64` |
| clippy with warnings as errors, for Linux and macOS; formatting | clean |

The filters of the random comparisons are drawn until the time is up, so the systems differ in their number. One kind of comparison did not find a real mistake: until the
one for mathematical functions was added, `log10` and others with another last digit went unnoticed on macOS.

## Earlier performance (before v0.0.28)

1,019 combinations of options, filters and inputs against `bjq`, three runs each on a loaded Apple M-series Mac (load about 318), with the release profile of this
repository. Every output was the same. Instructions do not depend on the load as much as time does; the times are not publishable.

| `hjq` / `bjq` | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.91 | 0.91 | 1.11 |
| Peak memory | 0.88 | 0.87 | 1.10 |

One combination needs more than 1.10 times the instructions, none more than 1.20 times the memory.

Text that is not ASCII was slow in the first translations, up to 2.4 times the instructions of `bjq` for `-R -s`, and no combination of the sweep showed it.
The sweep has 305 such combinations now. The cause was that text known to be UTF-8 was checked again, one byte after the other.

### What is left

One known difference, accepted with its reason:

| Combination | `hjq` / `bjq` | Why |
| --- | --- | --- |
| `("a,"*200000)\|split(",")\|length` | 1.11 instructions | 27.5 instructions more for each part (190 against 162). The machine code shows where: about 11 for looking whether both ends of a part are ends of characters, which Blood does not ask; 6 for a second pass over the list of parts, which are empty by then; 4 for putting the empty texts there; 3 for asking twice whether the list is full. Parts of 30 bytes need fewer instructions than in Blood |

Sorting was three more until Blood's sort, translated, took the place of the one in Rust's library. `unique` on 100,000 numbers with fractions went from 1.21 to 0.90 times
the memory of `bjq` and from 0.63 to 0.57 times its instructions, `sort|bsearch(1)` from 1.23 to 0.86 and from 0.64 to 0.57, and `unique` on 150,000 integers from 1.10 to 1.04 times the
instructions. The stable sort of the library takes room for all items.
