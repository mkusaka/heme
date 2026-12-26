# hjq

Port of Blood `bjq` 0.1.2 (`apps/bjq`, `pkg/regex`): the jq 1.8.2 language and command line.

## How bjq works

- A streaming framer cuts the input into documents. Recognized query shapes (identity, field projections, array maps, grouped folds, single-path edits) run directly on the text; everything else uses a tree evaluator.
- Number literals keep their digits until arithmetic touches them. Computed numbers are doubles.
- A loose reader handles what strict JSON does not, `--seq`, `--stream`, and every parse error.
- Math functions are software implementations, so results do not depend on the system's libm.
- Regular expressions are translated from Oniguruma syntax to one of two engines of `pkg/regex`: a table automaton, or a backtracker for lookaround, backreferences, and `$`.
- No threads and no `mmap`.

## How hjq works

- `parse.rs`: a recursive-descent parser fills one node arena. Names resolve to frame slots, and a fixed-point pass marks nodes that can produce more than one value.
- `eval.rs`: `one` evaluates single-output nodes and moves values through, so folds and updates edit in place when the value is not shared. `many` pushes a generator's outputs into a callback.
- `value.rs`, `jstr.rs`: 16-byte values with non-atomic reference counts. Objects keep insertion order and build a hash index only when they are large.
- `fast/`: bjq's plans over raw text. `plan.rs` recognizes the query, `scan.rs` checks the text and finds the members that the query names, and the other files write the answer.
- `fold.rs`: bjq's row-by-row plans for `--slurp` and for the elements of a top-level array.
- `stream.rs`: cuts the input into documents and tries, in this order, a direct plan, a fold, and the evaluator.
- `json.rs`: a strict parser handles whole documents; whatever it declines goes to the incremental `Reader`, which defines the loose syntax, the event streams, and the error positions.
- `regex.rs`: jq's regular expression builtins on `heme-regex`, the port of `pkg/regex`.
- `math.rs` calls `heme-math`, which holds bjq's math functions, transliterated, so that results are identical to the last bit.
- `time.rs`: civil dates are computed; only local time zones call `localtime_r`.
- The program runs on a thread with a large reserved stack because evaluation recurses natively.

Memory holds one 256 KiB buffer plus the current document. A regular file of up to 128 MiB is read whole when its first document does not fit in the buffer. `--slurp`, `-Rs`, and a document larger than the buffer hold all of it. There is no parallelism, as in bjq.

## Port map

"Same" means the same algorithm and data structures in idiomatic Rust. "Replaced" names what differs and why. Paths are relative to `apps/bjq` and `crates/heme-jq/src`.

| Blood | Heme | State |
| --- | --- | --- |
| `main.blood` | `cli.rs`, `lib.rs`, `os.rs` | same |
| `query.blood`, `query/parser.blood`, `query/primary.blood` | `parse.rs`, `ast.rs` | same grammar, limits and lowering |
| `query/diagnostics.blood` | `parse.rs` | same |
| `query/modules.blood` | `parse.rs` | same |
| `stack.blood` | `stack.rs`, `Run::deeper` | same budget; the stack is a 1 GiB thread instead of a raised `RLIMIT_STACK`, which macOS ignores for a running process |
| `plan.blood` | `fast/plan.rs` | same: field tries, predicates, projections, templates, array, document, edit, and by-key plans |
| `plan/flow.blood` | `ast.rs` (`plan_flow`), `eval.rs` | same analysis; products of generators nest as callbacks. The limit on nested products covers operators, objects and arguments, but not the computed keys of patterns and paths |
| `plan/ordered.blood` | `fold.rs` | same: endpoints without sorting, groups reduced to a summary |
| `plan/projection.blood` | `eval.rs`, `paths.rs` | replaced: `.a[k][j]` runs `j` and `k` in the same order, on a shared input instead of a borrowed frame |
| `fast/scan.blood` | `fast/scan.rs` | same: vector `stop_at`, trie walk, duplicate-name table with a hash table past 32 names |
| `fast/match.blood` | `fast/matching.rs` | same |
| `fast/doc.blood` | `fast/doc.rs`, `fast/stream.rs` | same, except that `std`'s sort replaces the radix sort of integer arrays (0.47 of bjq's instructions) |
| `fast/stream.blood` | `fast/stream.rs`, `fast/matching.rs`, `fold.rs` | same |
| `fast/stream/identity.blood` | `fast/identity.rs` | same: one pass below 128 KiB, otherwise check first and print straight into the free output buffer |
| `stream.blood` | `stream.rs`, `fold.rs` | same order of plans, whole-file read for direct plans, and exit status rules |
| `stream/input.blood`, `stream/reader.blood`, `stream/loose.blood` | `input.rs`, `json.rs` | same states and messages; one contiguous buffer and a strict parser replace the shared `Framer`, so a document is scanned once |
| `eval.blood`, `eval/stage.blood`, `eval/limited.blood`, `eval/streams.blood` | `eval.rs` | replaced: outputs go to a callback and an early stop unwinds with a cut. Blood keeps a list of continuations and a sink. Order, laziness, limits and depth accounting are the same |
| `eval/owned.blood` | `eval.rs` (`one`) | replaced: a value is moved, or shared by reference count, so there is no analysis of who reads `.` |
| `eval/binary.blood`, `eval/read_origin.blood` | `eval.rs`, `origin.rs` | same rules; the identity of what both sides read is the address of the shared value |
| `eval/calls.blood`, `eval/patterns.blood` | `eval.rs` | same |
| `eval/count.blood` | `eval.rs` (`count`, `counted_array`) | same |
| `paths.blood`, `paths/stage.blood`, `paths/continuation.blood`, `paths/step.blood`, `paths/recurse.blood` | `paths.rs` | replaced like `eval.blood`; a trail of shared links holds the path. Depth costs are the same |
| `paths/edit.blood`, `paths/assign.blood`, `paths/update.blood` | `paths.rs`, `eval.rs` | replaced: one writer, in place when the container is not shared. Blood has separate writers for fields, nested keys and elements to avoid copies. The order of faults of each is kept |
| `builtins.blood`, `builtins/with_arg.blood`, `builtins/shapes.blood`, `builtins/events.blood` | `builtins.rs`, `eval.rs` | same |
| `builtins/formats.blood` | `format.rs` | same |
| `builtins/regex.blood` | `regex.rs` | same, including the cache of 32 patterns |
| `builtins/elementary.blood`, `builtins/special.blood` | `math.rs`, `crates/heme-math` | same; also `std`'s software functions, bit for bit |
| `builtins/dates.blood`, `builtins/zone.blood` | `time.rs` | same |
| `stdlib.blood`, `stdlib/*`, `jq_stdlib.blood`, `jq_stdlib/*` | `eval.rs`, `builtins.rs`, `math.rs`, `time.rs` | same |
| `value.blood`, `value/*` | `value.rs`, `jstr.rs`, `ops.rs` | replaced: reference counts instead of owned buffers that are cloned. Ordering, equality, object layout and messages are the same |
| `format.blood` | `write.rs`, `num.rs` | same; the `zmij` crate finds the shortest digits of a double, with the algorithm that Blood's `std` ports. Checked against bjq on 1.5 million doubles, ties included |
| `pkg/regex` | `crates/heme-regex` | see `heme-regex.md` |

One part is not in bjq: `json::parse_part` checks but does not build members that the query cannot read (`ast::Reading`). It is a general property of any query, not a match for certain ones.

### Speed against bjq

Instructions relative to bjq on Apple Silicon, with user and system CPU time in parentheses; best of five runs on a busy machine.

| Workload | Before the 1 to 1 port | Now | Peak memory, bjq / hjq |
| --- | --- | --- | --- |
| ndjson-select-project | (1.51) | 0.86 (0.92) | 4 / 3 MiB |
| ndjson-regex-raw | (0.47) | 0.44 (0.45) | 5 / 4 MiB |
| array-group-aggregate | (0.52) | 0.61 (0.51) | 389 / 183 MiB |
| array-pretty-print | (1.25) | 0.89 (1.03) | 35 / 35 MiB |

- `array-group-aggregate` is faster because rows are shared. bjq copies each row into its group and again into `map(.ms)`; hjq adds a reference, which also halves the memory.
- `ndjson-regex-raw` needs the evaluator for each row. hjq builds only `.msg` and `.path`, and moves strings through the pipe. The regular expressions themselves cost the same as in bjq. The change from `regex-automata` to `heme-regex` took this workload from 2,615 to 2,550 million instructions; `scan`, `capture` and `split` need 14 to 34 % more than before and still about half of bjq's.
- Of 60 queries over the same kind of data, none needs more than 1.03 times bjq's instructions, and none more memory except `sort` on doubles (62 against 56 MiB).

## Test map

All 246 of bjq's tests are ported, one Rust test each, with the same inputs and expectations and a name made from the original one.

| Blood | Tests | Rust (`tests/blood`) | Ported |
| --- | --- | --- | --- |
| `builtins_tests.blood` | 26 | `builtins.rs` | 26 |
| `cli_path_fidelity_tests.blood` | 1 | `cli_path_fidelity.rs` | 1 |
| `cli_tests.blood` | 30 | `cli.rs` | 30 |
| `engine_tests.blood` | 45 | `engine.rs` | 45 |
| `execution_tests.blood` | 24 | `execution.rs` | 24 |
| `fast_array_whole_tests.blood` | 5 | `fast_array_whole.rs` | 5 |
| `language_tests.blood` | 46 | `language.rs` | 46 |
| `path_generator_tests.blood` | 8 | `path_generator.rs` | 8 |
| `path_tests.blood` | 14 | `path.rs` | 14 |
| `perf_mode_b_tests.blood` | 11 | `perf_mode_b.rs` | 11 |
| `read_origin_tests.blood` | 12 | `read_origin.rs` | 12 |
| `stdlib_tests.blood` | 24 | `stdlib.rs` | 24 |
| `test_support_tests.blood` | 0 | `support.rs` | helpers |

Some assertions inside them could not be carried over:

- `cli_path_fidelity`: decoding for a Windows target, which Heme does not support. Its file part runs only on Linux, as in the original, because APFS refuses names that are not UTF-8.
- `reads-dot and same-read-eq tables`: the two tables do not exist here (see `eval/owned.blood` above). The answers that depend on them are checked.
- `whole-file direct read ..`: the original varies the size limit for reading a file whole and looks at the capacity of its buffer. Here one run checks the answer.
- `the byte plan rejects ..`: the default depth limit of 128 of Blood's shared JSON parser. hjq has its own reader with jq's limit only.
- `the framer handles ..`: one buffer replaces the chunk buffer and the framer, so the check that the former is empty is gone. The bound of 64 bytes is checked.
- `a fold finds each key ..`: a budget of interpreter steps. The port compares CPU time for 2,000 and 8,000 items instead.
- Allocation limits count Rust's allocations. In-process standard streams became real processes, a full disk became a file size limit of zero, and the version and help texts name hjq.

`tests/process.rs`, `tests/fast_paths.rs` and the unit tests are additions.

## Limits

| Limit | Value |
| --- | --- |
| Parser nesting | 10,000 slots; an open object uses two |
| Value nesting | 65,536 |
| Nested function calls | 4,096 |
| `until`, `while`, `repeat`, and similar loops | 1,000,000 steps |

## Differences from bjq

- Nested calls are limited to 4,096 everywhere. On macOS bjq stops after a few hundred because of its 8 MB stack. Recorded as a known divergence.
- `--version`, `--help`, and `--build-configuration` name hjq.

Differences from jq are the ones bjq has. For example, `JQ_COLORS` is ignored and `--help` has bjq's text.

## OS specifics

- A reader that closes the pipe ends the process with SIGPIPE, or with exit code 2 if the parent ignored the signal.
- Closed standard descriptors are recorded before Rust's runtime reopens them, so they are reported as errors.
- Error texts for files come from the system.

## Verification

- Conformance: `heme-conformance hjq`. It holds bconform's 233 `bjq` cases (with shorter generated logs), its manifest, every table of Blood's own bjq tests, and cases for each option, module lookup, loose and malformed input, invalid UTF-8, and time zones.
- bconform's differential run against jq 1.8.2 passes all 233 cases, as it does for bjq.
- `tests/process.rs`: early close, SIGINT, closed descriptors, `/dev/full` on Linux, terminal color, streaming, read boundaries, depth limits, and exact usage errors.
- `tests/fast_paths.rs`: random good and bad documents give the same result with and without the plans over raw text.
- Random comparison with the bjq binary, without a remaining difference: generated filters, malformed inputs with random options, queries that take the plans over raw text, 69,000 regular expressions since the change to `heme-regex`, and numeric, date, and format expressions.
- 57 math functions printed the same results as bjq on 12,000 random inputs.
- Not checked: execution on Linux.
