# hjq

Port of Blood `bjq` 0.1.2 (`apps/bjq`, `pkg/regex`): the jq 1.8.2 language and command line.

## How bjq works

- A streaming framer cuts the input into documents. Recognized query shapes (identity, field projections, array maps, grouped folds, single-path edits) run directly on the text; everything else uses a tree evaluator.
- Number literals keep their digits until arithmetic touches them. Computed numbers are doubles.
- A loose reader handles what strict JSON does not, `--seq`, `--stream`, and every parse error.
- Math functions are software implementations, so results do not depend on the system's libm.
- Regular expressions are translated from Oniguruma syntax to one of two engines: a table automaton, or a backtracker for lookaround, backreferences, and `$`.
- No threads and no `mmap`.

## How hjq works

- `parse.rs`: a recursive-descent parser fills one node arena. Names resolve to frame slots, and a fixed-point pass marks nodes that can produce more than one value.
- `eval.rs`: `one` evaluates single-output nodes and moves values through, so folds and updates edit in place when the value is not shared. `many` pushes a generator's outputs into a callback.
- `value.rs`, `jstr.rs`: 16-byte values with non-atomic reference counts. Objects keep insertion order and build a hash index only when they are large.
- `json.rs`: a strict parser handles whole documents; whatever it declines goes to the incremental `Reader`, which defines the loose syntax, the event streams, and the error positions.
- Two shortcuts replace bjq's query-shape fast paths:
  - `.` checks the text (syntax, UTF-8, duplicate names) and lays it out without building values.
  - A static pass finds which members of the input a query can look at. The others are checked but not built.
- `rx.rs`: one parser for both dialects. Patterns lower to `regex-automata` where that is exact; the rest use a backtracker with a limit of 10 million steps per start position.
- `libm.rs`: bjq's math functions, transliterated, so that results are identical to the last bit.
- `time.rs`: civil dates are computed; only local time zones call `localtime_r`.
- The program runs on a thread with a large reserved stack because evaluation recurses natively.

Memory holds one 256 KiB buffer plus the current document. A regular file of up to 256 MiB is read whole when its first document does not fit in the buffer. `--slurp`, `-Rs`, and a document larger than the buffer hold all of it. There is no parallelism.

## Limits

| Limit | Value |
| --- | --- |
| Parser nesting | 10,000 slots; an open object uses two |
| Value nesting | 65,536 |
| Nested function calls | 4,096 |
| `until`, `while`, `repeat`, and similar loops | 1,000,000 steps |
| Regular expression repetition | 4,096, or 65,535 with the backtracker |
| Regular expression groups | 64, or 16,384 with the backtracker |

## Differences from bjq

- Nested calls are limited to 4,096 everywhere. On macOS bjq stops after a few hundred because of its 8 MB stack. Recorded as a known divergence.
- Which of two errors is reported can differ when an update both targets a string slice and fails to compute the new value. bjq's own answer depends on the surrounding expression.
- When bjq streams a top-level array through a fold (`last`, `sort`, `group_by(f)`), a parse error inside the array can name the previous column, and an error for a bare word after the array the previous line.
- `(?-u)` in a regular expression selects ASCII classes, but matching still works on characters, not bytes. bjq's size limits on compiled automata are not reproduced.
- A lookbehind that captures under a repetition can report another of its possible captures.
- `--version`, `--help`, and `--build-configuration` name hjq.

Differences from jq are the ones bjq has. For example, `JQ_COLORS` is ignored and `--help` has bjq's text.

## OS specifics

- A reader that closes the pipe ends the process with SIGPIPE, or with exit code 2 if the parent ignored the signal.
- Closed standard descriptors are recorded before Rust's runtime reopens them, so they are reported as errors.
- Error texts for files come from the system.

## Verification

- Conformance: `heme-conformance hjq`. It holds bconform's 233 `bjq` cases (with shorter generated logs), its manifest, every table of Blood's own bjq tests, and cases for each option, module lookup, loose and malformed input, invalid UTF-8, and time zones.
- `tests/process.rs`: early close, SIGINT, closed descriptors, `/dev/full` on Linux, terminal color, streaming, read boundaries, depth limits, and exact usage errors.
- `tests/fast_paths.rs`: random good and bad documents give the same result with and without the shortcuts.
- Random comparison with the bjq binary during the port: about 15,000 generated filters, 13,000 malformed inputs with random options, 300,000 regular expressions, and 24,000 numeric, date, and format expressions. The remaining differences are listed above.
- 57 math functions printed the same results as bjq on 12,000 random inputs.
- Not checked: execution on Linux.
