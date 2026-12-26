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
  answer through calls until nothing changes. No array-or-scalar checks remain at run time.
- `compile.rs`, `code.rs`: register bytecode with two banks, unboxed numbers and values. The typed part is the
  operand: each one is a tagged reference to a number register, a value register, a global, a constant or a
  record field, and instructions read it in place. `a[$1] += $2` is one instruction that copies no text.
  Where Blood pins field references at run time, the compiler copies an operand only when a later operand of
  the same instruction could change it. Comparisons fuse with their jumps, and loops test at the bottom.
- `vm.rs`: the interpreter, with call frames on the heap (limit 100,000, as in Blood).
- `bstr.rs`, `value.rs`: 16-byte values and a counted byte string in one allocation.
- `array.rs`: insertion-ordered entries with a `hashbrown` table of positions. Arrays with keys 0.. or 1.. in
  order have no table at all.
- `scan.rs`, `record.rs`, `input.rs`: lazy splitting with NEON or SSE2 block masks, and one pass over the whole
  input for the separators of a regex `RS`.
- `regex.rs`: translates EREs for `regex-automata`. Its search gives the leftmost start, and an anchored lazy
  DFA that keeps all alternatives alive gives the longest end. Literals and byte sets bypass both.
- `num.rs`, `format.rs`: number parsing and `printf`, with fast paths that are used only when their rounding is
  provably exact.
- `main` is the C entry point. The Rust runtime would ignore SIGPIPE before `main` could see how it was set.

Not ported: the optimizer passes and most of the whole-program shortcuts. Two shortcuts exist: a program whose
only rule starts with a `/literal/` skips records without it, and a program with only `END` counts lines.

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

## Known differences

- `ARGV[0]` and messages say `hawk`.
- In UTF-8 mode, text that contains ill-formed bytes is searched through a copy where each one becomes a
  character in U+E0F80..U+E0FFF. A `\xHH` escape therefore also matches those unassigned characters.
- Size limits on compiled regexes differ: hawk allows 256 MiB per pattern, Blood counts nodes and caps its
  cache at 8 MiB. Neither limit was reached by the test programs.

## Verification

macOS ARM64, stable toolchain, release build:

- Conformance: 732 cases, all matching, with no divergences and no ignored output. 526 are written for
  this port and 206 reuse program texts from `apps/bawk2/*_tests.blood`, with results recorded from the
  oracle. The locale cases of `tools/bconform/manifests/bawk.json` are the `manifest-*` cases. Its process cases
  (early close, SIGINT, closed stdout, `/dev/full`) are in `crates/heme-awk/tests/process.rs`.
- `cargo nextest run -p heme-awk`: 31 tests. The 11 process tests also pass on the Blood binary
  (`HAWK_TEST_BIN=.../bawk`). The `/dev/full` test needs Linux and has not run yet.
- Differential fuzzing against the oracle, with no mismatch in the final build: random regexes and texts with
  ill-formed bytes, `printf` specs, numeric strings, `FS`/`RS` combinations, and small random programs.
- `tolower`, `toupper` and the 12 named classes give the same result for every Unicode scalar value.
- Miri passes on the tests of `bstr.rs`.
- `cargo check --target x86_64-unknown-linux-gnu` passes. Nothing has run on Linux.

## Provisional benchmark

`benchmarks/workloads/hawk.toml`, 5 runs, on a machine with a load average above 300. User time is the less
disturbed figure. These numbers are not for publication.

| Workload | Blood user / wall | Heme user / wall |
|---|---|---|
| group-sum | 66 / 165 ms | 63 / 124 ms |
| regex-gsub | 61 / 117 ms | 69 / 134 ms |
| literal-filter | 4.0 / 12.4 ms | 5.1 / 15.2 ms |
| interpreter-loop | 364 / 954 ms | 151 / 351 ms |

In single timings, Blood is several times faster on the shapes it handles as whole programs, such as
`{ print $2, $5 }`, `$3 > 500 { c++ }` and `{ gsub(/item/, "x"); print }`. It is also faster on a bare
`for (i = 0; i < n; i++) s += i`.
