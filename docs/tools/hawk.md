# hawk

Port of `bawk` 0.2.0 (`apps/bawk2`, which uses `pkg/regex`) at the pinned commit, translated by `blood2rs`: POSIX awk with
the usual `func`, `**`, `-e`, `/dev/std*` and `-safe` additions. The reference is Blood v0.0.28. Only `Cargo.toml`, the head
of `src/lib.rs`, and `src/bin.rs` are written by hand. Each file of Blood is the Rust file of the same name; `src/expanded`
holds what Blood's derives stand for.

## Blood's design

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

## Where the translation needs more than the source says

`edits/hawk.patch` labels the outer loop in `opt/num_loop.rs` so `continue` can cross the labeled search block. No `unsafe` is needed. Two settings of the translator belong to this tool.

- Three fields are `Rc<T>`: `InputReader.buf`, `RecordState.owned_rec`, and `RegexCacheEntry.re`. Blood lets a function
  hold a view of the record, or a compiled regex, while the object that owns it is handed on as `mut`, and proves that the
  function leaves that part alone. Rust has no way to say so. A view that stays while its owner is handed on holds the
  value with a count, and every write goes through `Rc::make_mut`. A write that meets a second holder would copy the
  whole input buffer. That was counted and does not happen (see Checks).
- 33 functions are `#[inline(never)]`: `vm_run_num_loop` and most of `vm_op_*`. LLVM puts a function with one caller into
  it, and the loop of the interpreter then runs out of registers. In the pinned `bawk` for macOS ARM64 these functions are
  calls. That was read from the machine code: the handler of each instruction was followed from the jump table to every
  call that it reaches, and compared with the same handler of `hawk`. Six more functions of the family are left to the
  compiler, because they are not clearly calls there (`vm_op_enter_num_loop` is not).

## Behaviour kept from Blood

Checked against `bawk`, and different from POSIX or from gawk:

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

## Differences

- `ARGV[0]` and messages say `hawk`, and `--version` gives the version of the crate.
- The simulated file system, clock and processes of Blood's tests are translated too, so the tests do not touch real files
  where Blood's do not.
- Closed standard streams: see "Closed standard streams" in `heme-rt.md`.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bawk2/array_tests.blood` | 14 | `tests/array.rs` | 14 |
| `apps/bawk2/compound_assign_tests.blood` | 4 | `tests/compound_assign.rs` | 4 |
| `apps/bawk2/eval_parity_tests.blood` | 5 | `tests/eval_parity.rs` | 5 |
| `apps/bawk2/fmt_tests.blood` | 11 | `tests/fmt.rs` | 11 |
| `apps/bawk2/inline_budget_tests.blood` | 1 | `tests/inline_budget.rs` | 1 |
| `apps/bawk2/num_tests.blood` | 13 | `tests/num.rs` | 13 |
| `apps/bawk2/opt_tests.blood` | 29 | `tests/opt.rs` | 29 |
| `apps/bawk2/parser_tests.blood` | 10 | `tests/parser.rs` | 10 |
| `apps/bawk2/pinv_tests.blood` | 2 | `tests/pinv.rs` | 2 |
| `apps/bawk2/prefilter_arr_len_tests.blood` | 2 | `tests/prefilter_arr_len.rs` | 2 |
| `apps/bawk2/record_tests.blood` | 12 | `tests/record.rs` | 12 |
| `apps/bawk2/regex_ere_tests.blood` | 15 | `tests/regex_ere.rs` | 15 |
| `apps/bawk2/spine_tests.blood` | 16 | `tests/spine.rs` | 15 |
| `apps/bawk2/streams_tests.blood` | 10 | `tests/streams.rs` | 10 |
| `apps/bawk2/value_parity_tests.blood` | 2 | `tests/value_parity.rs` | 2 |
| `apps/bawk2/vm_tests.blood` | 49 | `tests/vm.rs` | 49 |
| Total | 195 | | 194 |

195 upstream tests, 194 translated. Without one: "derive_bytecode_tag fails with Refused on invalid targets".
It calls a function that runs in Blood's compiler and checks that it refuses its input. The translation starts from what
such functions produce, so there is nothing to call. All 7 limits of `@budget(max_heap_allocs)` are checked.

## Earlier checks (Blood v0.0.25)

| Check | Where | Result |
| --- | --- | --- |
| Upstream tests, and `tests/process.rs` of the first port (signals, closed output, terminals) | Linux x86-64 and ARM64, macOS ARM64 | all pass |
| `conformance/cases/hawk.toml` with `bawk` run beside it | the same three | 732 of 732 |
| `tools/bconform`, the cases of `bawk` | macOS ARM64 | 23 pass, 0 differ, 11 skipped by the manifest |
| Random programs, regular expressions, records, numbers and `printf` formats against `bawk` | Linux x86-64, macOS ARM64 | 58,000 and 35,000 runs, 0 differences |
| `sin`, `cos`, `atan2`, `exp`, `log`, `^` with 17 digits against `bawk` | all three | 4,500 runs of 60 lines each, 0 differences |
| Copies of a shared field (see above) | Linux x86-64 | 1,009 runs, 0 copies; a control that counts every write counted them |
| What the translator reads and does not use (`reads.py`) | | 1,759 items, nothing without a reason |
| SIMD operations, value by value with Blood | macOS ARM64 | all 22 kinds of `hawk` and all 27 of `heme-regex` |

Not done: the comparison of the intermediate code of both compilers, which `hsed` has.

The random comparisons had no math functions at first, and passed while the translation called the C library of the system
for them. That gives other last digits than Blood, on every system. A test of the sign of `log(-1)` on x86-64 showed it.

## Performance

243 combinations of programs, options and inputs against `bawk`, three runs each on a loaded Apple M-series Mac (load about
180), with the release profile of this repository. Every output was the same. Times are left out, because the load changes them.

| `hawk` / `bawk` | Geometric mean | Median | Largest |
| --- | --- | --- | --- |
| Instructions | 0.91 | 0.91 | 1.07 |
| Peak memory | 0.81 | 0.80 | 0.96 |

No combination needs more than 1.10 times the instructions. The largest are `wide sum` (1.07), `long concat fields` (1.07), `tiny $3 $2` (1.05).

The first port needed fewer instructions than this one on some workloads, because it had another design there: 16-byte
instructions whose operands can be fields, and numeric loops that check their types at the start instead of proving them.
It measured 0.38 times Blood's instructions on `interpreter-loop`, 0.60 on `count-field`, and 0.66 on `sum-loop`. The
translation gives that up on purpose.

Four workloads of `benchmarks/` take longer than with the first port, and less time than with Blood. Wall time on an AMD EPYC 7763 (Linux, all three built
for x86-64-v3) on 2026-12-28, the least of three rounds of 10 runs, in which the programs took turns:

| Workload | Blood | First port | Translation | Translation / Blood |
| --- | --- | --- | --- | --- |
| `interpreter-loop` | 472.7 ms | 222.5 ms | 404.5 ms | 0.86 |
| `gsub-print` | 22.3 ms | 13.4 ms | 20.3 ms | 0.91 |
| `count-field` | 19.7 ms | 14.6 ms | 18.5 ms | 0.94 |
| `sum-loop` | 94.4 ms | 68.4 ms | 84.9 ms | 0.90 |

The first port is at the tag `before-conversion`; the design of the loop of its VM is a candidate for making `hawk` faster.
