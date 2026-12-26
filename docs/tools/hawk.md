# hawk

Port of Blood `bawk` 0.2.0 (`apps/bawk2`, with the runtime matcher of `pkg/regex`): POSIX awk with the usual
`func`, `**`, `-e`, `/dev/std*` and `-safe` additions.

## How bawk works

- The parser and the lowering pass use explicit stacks, so nesting is limited by a count (65,536) and not by the
  native stack.
- Programs become 8-byte instructions over three typed register banks: integers, floats and tagged values.
  Before that an SSA-like IR goes through inlining, constant folding, common-subexpression elimination, loop
  hoisting, whole-program type inference and unboxing of numeric globals. Pure numeric loops run in a separate
  loop with `i64` registers that falls back to `f64` when a result leaves the exact range.
- A field loaded into a register is only a reference to the record. Anything that changes the record first
  copies ("pins") the references still alive.
- Strings live in a reference-counted pool and grow in place when unshared.
- Arrays keep insertion order in paged columns, with an open-addressed table hashed by keyed SipHash.
- Input is read in 64 KiB pieces and never mapped. Field splitting is lazy and uses SIMD masks. A few whole
  program shapes (literal rules, `gsub` and `print`, sums and counts of a field, line counts) skip the
  interpreter and run over the buffered chunk.
- Matching is leftmost-longest on DFAs, with a Pike VM as fallback, and literal, byte-set and Teddy shortcuts.
- There is one thread. Records depend on each other, so neither version runs rules in parallel.

## How hawk works

- `lexer.rs`, `parser.rs`, `ast.rs`: the same grammar, precedence and messages, also with explicit stacks. The
  passes after it recurse, and very deep trees get a thread with a larger stack for that.
- `symbols.rs`: decides which names are arrays by walking the program in evaluation order, then spreads the
  answer through calls. As in Blood it stops after 64 rounds. A name that is still both is decided by its first
  use at run time (`UseScalar`, `UseArray`).
- `compile.rs`, `code.rs`: register bytecode with two banks, unboxed numbers and values. The typed part is the
  operand: each one is a tagged reference to a number register, a value register, a global, a constant or a
  record field, and instructions read it in place. `a[$1] += $2` is one instruction that copies no text.
  Where Blood pins field references at run time, the compiler copies an operand only when a later operand of
  the same instruction could change it. Comparisons fuse with their jumps, and loops test at the bottom.
- `opt.rs` works on virtual registers: inlining, folding, copy propagation, common subexpressions, dead code,
  hoisting out of loops, `print sprintf(...)` fusion, and register assignment by linear scan.
- `opt/num_loop.rs`, `vm/num_loop.rs`: a loop over plain numbers gets a second version on 32 `f64` slots, or on
  `i64` ones when it only adds and compares. It checks the values when it starts and leaves anything that is not
  a number to the ordinary code.
- `opt/item_loop.rs`, `vm/item_loop.rs`: counted loops over fields or elements such as `for (...) c[$i]++`.
- `prefilter.rs`: text that a record must contain for any rule to matter, searched for in the whole buffer.
- `vm/stream.rs`: program shapes that run over the buffer without the interpreter: `gsub` or `sub` and `print`,
  `print`, case conversion, sums of lengths, counting records or non-empty records, and printing, comparing,
  adding up or grouping by a few fields.
- `vm.rs`: the interpreter, with call frames on the heap (limit 100,000, as in Blood).
- `bstr.rs`, `value.rs`: 16-byte values and a counted byte string in one allocation.
- `array.rs`: insertion-ordered entries in pages of 65,536, key text in 1 MiB chunks, and a `hashbrown` table of
  positions. Arrays with keys 0.. or 1.. in order have no key text and no table.
- `scan.rs`, `record.rs`, `input.rs`: lazy splitting with block masks (`heme-simd`), and one pass over the whole
  input for the separators of a regex `RS`.
- `regex.rs`: translates EREs for `heme-regex` and keeps literals, byte sets, prefixes and Teddy sets out of it.
  `lru.rs` bounds the caches of run-time regexes and formats to 256 entries and 8 MiB each.
- `num.rs`, `format.rs`: number parsing and `printf`, with fast paths that are used only when their rounding is
  provably exact.
- `sys.rs`: files, standard streams, environment and processes. Unit tests replace it, as Blood's tests replace
  its service layers.
- `main` is the C entry point. The Rust runtime would ignore SIGPIPE before `main` could see how it was set.

## Port map

Blood files are under `apps/bawk2`, Heme files under `crates/heme-awk/src`. "Same" means the same algorithm, fast
paths and limits. "Replaced" means another way to the same results.

| Blood | Heme | State | Notes |
|---|---|---|---|
| `package`, `defs` | `ast.rs`, `code.rs`, `vm.rs` | same | The macro that numbers opcodes is a Rust enum. |
| `syntax`, `parser` | `lexer.rs`, `ast.rs`, `parser.rs` | same | |
| `main` | `main.rs`, `sys.rs` | same | No hash key is read from the system, so there is no failure of it to report. |
| `utf` | `utf.rs` | same | Substring search is `memchr::memmem`, also linear. |
| `num` | `num.rs` | same | Exact digits come from `core`'s formatter instead of a base-10^9 one. |
| `fmt` | `format.rs`, `lru.rs` | same | The cache is found by hash instead of a scan. |
| `value` | `value.rs`, `bstr.rs` | replaced | A string is a counted allocation instead of a numbered slot in a pool, and frees itself. In-place growth, copy on write and the limit on reused buffers are the same. |
| `array` | `array.rs`, `scan.rs` | same | Pages, chunks, compaction and iteration rules. A value is stored whole instead of as tag, payload and string id. `hashbrown` with a seed per array replaces the SipHash table. |
| `record` | `record.rs`, `input.rs`, `scan.rs` | same | Without the `\r\n` mode for Windows. |
| `regex_ere` | `regex.rs`, `prefilter.rs`, `lru.rs` | same | `pkg/regex` is the crate `heme-regex`. |
| `streams` | `streams.rs` | same | Adjacent parts of the input are joined before they are copied to the output buffer, not written from the input buffer. |
| `ir`, `opt/emit` | `code.rs`, `opt.rs` | replaced | Instructions are 16 bytes with operands that can be fields, globals or constants, so fewer are needed and none has a side table for wide operands. |
| `opt`, `opt/lower` | `compile.rs`, `opt.rs` | same | |
| `opt/callgraph` | `symbols.rs`, `prefilter.rs`, `opt.rs` | same | Effects spread until they settle instead of 32 calls far. |
| `opt/inline`, `opt/fold`, `opt/licm` | `opt.rs` | same | Up to 32 instructions, two rounds of inlining, four of folding. |
| `opt/num_loop` | `opt/num_loop.rs` | replaced | Types are checked when a loop starts, not proven before. |
| `opt/prefilter` | `prefilter.rs` | same | |
| `opt/types_demand`, `opt/unbox` | `compile.rs`, `opt/num_loop.rs` | replaced | No whole-program types. A global always has its tag, which costs one test. Which fields are needed is found while compiling. |
| `opt/ownership` | `opt.rs`, `compile.rs` | same | `Move` for the last use, `sprintf` fusion. References to the record are copied by the compiler where needed. |
| `vm`, `vm/exec`, `vm/eval`, `vm/mem`, `vm/io`, `vm/helpers`, `vm/arrays` | `vm.rs`, `vm/num_loop.rs` | same | |
| `vm/builtins`, `vm/format`, `vm/record` | `vm.rs`, `format.rs`, `record.rs` | same | |
| `vm/fast_paths` | `vm/item_loop.rs`, `scan.rs`, `record.rs` | same | Including records of which one field is ever read. |
| `vm/stream` | `vm/stream.rs`, `prefilter.rs` | same | |

Nothing is missing. For the replaced parts, compare `sum-loop`, `interpreter-loop` and the instruction counts below.

## Test map

Every test in `apps/bawk2` has one Rust test with the same input and expected values and a name derived from the
original. The tests of `pkg/regex` are listed in [heme-regex.md](heme-regex.md).

| Blood test file | Tests | Rust file (`src/tests/`) | Ported | Not ported |
|---|---:|---|---:|---:|
| `array_tests.blood` | 14 | `array.rs` | 14 | 0 |
| `fmt_tests.blood` | 11 | `fmt.rs` | 11 | 0 |
| `num_tests.blood` | 13 | `num.rs` | 13 | 0 |
| `opt_tests.blood` | 27 | `opt.rs` | 27 | 0 |
| `parser_tests.blood` | 9 | `parser.rs` | 9 | 0 |
| `record_tests.blood` | 12 | `record.rs` | 12 | 0 |
| `regex_ere_tests.blood` | 13 | `regex_ere.rs` | 13 | 0 |
| `spine_tests.blood` | 16 | `spine.rs` | 12 | 4 |
| `streams_tests.blood` | 10 | `streams.rs` | 10 | 0 |
| `value_parity_tests.blood` | 1 | `value_parity.rs` | 1 | 0 |
| `vm_tests.blood` | 38 | `vm.rs` | 37 | 1 |
| Total | 164 | | 159 | 5 |

Not ported, because what they test does not exist here:

- "wide operand binary search and jump target codec": operands are 32 bits wide and need no side table.
- "exec_raw_args fails closed with exit 2 when OS entropy fails": no entropy is read.
- "Val and SpecialVar inline tag constants match BytecodeTag" and "derive_bytecode_tag fails with Refused on invalid
  targets": Blood's macro for numbering enums, and hand-written copies of the numbers.
- "StrPool.try_alloc_swap rejects oversized buffers and preserves empty buffers": there is no pool to swap buffers with.

Parts left out of ported tests, each with a note at the test:

- `num`: how many bytes a number took and whether there was one. The parser returns the value and whether the text
  counts as a number.
- `record`: the `\r\n` mode for Windows.
- `vm`: the copies of opcode numbers, and the overflow check on 32-bit stack positions, which are 64 bits wide here.
- `opt`: tests on hand-made instructions run the same program from source. Where Blood expects *no* numeric loop, or
  a mask of effects, the test checks the result of the program and the facts that are kept separately. Limits that
  make Blood assume the worst after 32 calls are not there.
- `streams`, `regex_ere`: positions within the queue of borrowed output, and the helpers that size an output buffer.
- `array`, `spine`: positions of iterators, slot numbers, cached hashes and reference counts that stop at the maximum.

Instead of comparing counts of string slots, the tests check that no string is alive after a run. `@budget` tests use
a counting allocator.

## Behavior worth knowing (same as bawk)

Checked against the oracle, and different from POSIX or from gawk:

- `substr("hello", 0, 2)` is `he`. Characters before the start of the string do not use up the length.
- `srand()` returns 1 for the initial seed. The sequence is the BSD `random()` one.
- `cmd | getline` and `getline < file` do not change `NR`.
- `for (k in a)` visits keys in insertion order. Keys added during the loop are not visited.
- Matching is leftmost-longest everywhere: `match`, `sub`, `gsub`, `split`, `FS` and `RS`. For example,
  `match("abcd", /a|ab|abc/)` sets `RLENGTH` to 3.
- A lone `)` in a regex is an ordinary character, intervals go up to 255, and nesting stops at 32 groups.
- In UTF-8 locales an ill-formed byte is one character. `.` and negated sets match it, `\xHH` names it, and it
  belongs to no named class. A raw byte escape never matches part of a well-formed character.
- Extra function arguments are evaluated and ignored.
- An infinite or NaN argument to `%d` prints 0. Outside `printf`, such values print as `+inf` or `+nan`.
- A regex `RS` reads all input before the first record, up to 256 MiB.
- Standard output is not line buffered on a terminal; use `fflush()`.
- With the default SIGPIPE action, a closed standard output kills the process. If SIGPIPE is ignored, or once
  the program has opened an output pipe, the exit status is 2 without a message.

- Regex literals count against a budget of 256 patterns and 8 MiB. A program beyond it is rejected.

## Known differences

- `ARGV[0]` and messages say `hawk`.
- A chain of more than 64 calls that hands on a variable used both as a scalar and as an array fails in both programs,
  but in some of these cases with the other of the two messages, or one statement later.

## Verification

macOS ARM64, stable toolchain, release build:

- Conformance: 732 cases, all matching against the recorded results and live against the oracle, with no divergences
  and no ignored output. 526 are written for this port and 206 reuse program texts from Blood's tests. The locale
  cases of `tools/bconform/manifests/bawk.json` are the `manifest-*` cases. Its process cases (early close, SIGINT,
  closed stdout, `/dev/full`) are in `crates/heme-awk/tests/process.rs`.
- `cargo nextest run -p heme-awk`: 202 tests, of which 159 are ports of Blood's. The `/dev/full` test needs Linux and
  has not run.
- Differential fuzzing against the oracle without a mismatch: 6,500 small programs, 6,000 numeric loops, and 1,500 each
  of regexes, `FS`/`RS` combinations, numeric strings and `printf` formats. Of 600 programs with undecided names (see
  Known differences) 48 differed in the message.
- Limits of regex literals (256 and 257 patterns, patterns of 0.5 to 2 million characters) and raw bytes in UTF-8 give
  the oracle's results.
- Miri passes on the tests of `bstr.rs` and on `scan::append`.
- Clippy passes for macOS ARM64 and `x86_64-unknown-linux-gnu`. Nothing has run on Linux.

## Benchmark

`benchmarks/workloads/hawk.toml`, 5 runs, medians, on a machine with a load average of 50 to 150. CPU is user and
system time. "Before" is the port without the optimizer, the program shapes and `heme-regex`.

| Workload | CPU, ms: Blood | Before | Heme | Instructions, M: Blood | Before | Heme |
|---|---:|---:|---:|---:|---:|---:|
| group-sum | 66.2 | 70.7 | 65.3 | 1030 | 911 | 882 |
| regex-gsub | 65.3 | 73.3 | 61.0 | 974 | 915 | 846 |
| literal-filter | 8.6 | 8.4 | 8.6 | 71 | 81 | 68 |
| interpreter-loop | 367.4 | 155.6 | 152.9 | 6031 | 2357 | 2321 |
| print-fields | 13.0 | 49.2 | 14.5 | 148 | 635 | 163 |
| count-field | 18.0 | 56.6 | 13.6 | 238 | 594 | 142 |
| gsub-print | 20.7 | 76.8 | 21.2 | 240 | 1132 | 188 |
| sum-loop | 103.1 | 157.6 | 48.0 | 1108 | 1889 | 727 |

Peak memory is 2.2 to 3.2 MiB against Blood's 3.4 to 4.2 MiB. With a million keys it is 52 against 54 MiB.

Slower than Blood in single measurements, all with less memory: `{ print $2, $5 }` by 7 to 12 %, a `gsub` with a
replacement of the same length by 16 %, and `$2 ~ /^a/` with printing by 17 %. The first needs 10 % more instructions
to copy fields. The other two need fewer instructions than Blood, so what remains is waiting: branches on random data
and copying lines.
