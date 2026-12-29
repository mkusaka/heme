# Blood, Rust and Grace

Sixteen of the twenty Blood tools, written a third time, in [Grace](https://grace.egoist.dev/) 0.2.12 (`egoist/grace`, 28 December 2026), and compared with Blood v0.0.25 and with Heme. The ports are in [`grace/`](../grace), the numbers in [`grace/RESULTS.md`](../grace/RESULTS.md).

![CPU time, memory and binary size of Grace, Rust and Blood](../grace/chart.svg)

## In short

- **Behavior:** the ports pass 9,049 of the 9,060 conformance cases, on macOS ARM64, Linux ARM64 and Linux x86-64 alike. The other 11 need something that Grace does not give a program.
- **CPU time:** 1.8 times Blood on the published workloads, 2.4 to 2.7 times on work that the ports had not been prepared for. Heme takes 0.93 to 0.95 and 0.91 to 0.95.
- **Time:** 2.4 to 2.7 times Blood, because Grace has no threads.
- **Memory:** 4.2 to 4.5 times Blood in the mean, and 130 times in the worst case. Grace reads files whole, Blood most of them in blocks.
- **Size:** the programs are 0.06 to 0.33 times as large as Blood's.
- **The compiler cannot be trusted yet.** It accepts calls of methods that do not exist and returns 0. See [below](#programs-that-compile-and-are-wrong).

## What was ported, and how far

| Tool | Cases passed | Lines of Blood (application) | Lines of Grace (all) |
|---|---|---:|---:|
| hwc | 104 of 104 | 3,459 | 750 |
| hhash | 109 of 109 | 1,277 | 943 |
| hfzf | 300 of 300 | 1,659 | 1,182 |
| htoml | 577 of 577 | 1,025 | 2,208 |
| hcsv | 605 of 605 | 6,445 | 1,333 |
| hdiff | 314 of 314 | 2,107 | 1,532 |
| hsort | 322 of 330 | 10,226 | 1,755 |
| hloc | 134 of 134 | 3,848 | 1,668 |
| hmd | 345 of 345 | 401 | 2,384 |
| hsd | 476 of 476 | 3,922 | 3,923 |
| hsed | 898 of 898 | 9,941 | 5,008 |
| hfd | 399 of 402 | 9,517 | 4,526 |
| hbat | 447 of 447 | 11,596 | 6,330 |
| hgrep | 1,425 of 1,425 | 29,954 | 6,307 |
| hawk | 732 of 732 | 28,025 | 11,703 |
| hjq | 1,862 of 1,862 | 35,059 | 7,042 |
| **All** | **9,049 of 9,060** | **158,461** | **58,594** |

Tests are not counted. The lines of Blood leave out its shared packages and its standard library; those of Grace include everything that a port brings along, such as 2,800 lines or more of regular expressions and Unicode tables. The ports are shorter because they leave things out: threads,
reading in blocks, most of the vector code, and many special paths.

This is **not** a one-to-one port as Heme is. The behavior is Blood's; the structure often is not. Four tools are missing: `bdu` needs the blocks and inodes of files, `bbench` the times and memory of its children, `bpm` signals and process groups, and `bsqlite` locks and writing into the middle of a file.
Grace 0.2.12 has none of these.

Cases that fail: 8 of `hsort`, which would have to sort through temporary files, and 3 of `hfd`, which ask for the owner or the device of a file. Both say so and exit with 2.

**Outside of the cases** the ports were compared with Blood on random input by generators that their authors had not seen. After the repairs 1,500 to 10,000 inputs for each of `hwc`, `hhash`, `hfzf`, `hcsv`, `htoml`, `hsort`, `hdiff`, `hmd`, `hsd`, `hsed`, `hgrep` and `hawk` showed no difference
(`hwc` 840, `hhash` 264, `hfzf` 400). `hjq` differs in 24 of 4,844 filters, mostly in the text of a second error in a filter that is wrong twice; `env` and `$ENV` do not work, since Grace cannot list the environment. `hfd`, `hloc` and `hbat` were compared with the generators of their authors only.

What random input does not show: the ports read all input before they work, die or stay silent when the output is closed, and guess the reason of an error from the metadata of the file.

## Speed

Two sets of commands, because one was not enough. The published workloads of `benchmarks/workloads` were known to the authors of the ports, and each port was made faster with them in view. At first that gave wonderful numbers and little else: `hawk` recognized the loop of one workload and ran it in 0.14 times
Blood's time, while the same loop with `s += i*i` took 229 times as long and 525 MiB. So a second set was kept back, and used to judge the ports and to send them back. The published table is still a little too kind; the second is nearer to what a user gets. (The author of `hawk` was told in the
last round which *kinds* of programs were slow, though not the programs.)

Where Grace is faster than Blood:

- Regular expressions with captures in `sed` and `sd`: 0.03 to 0.5 times Blood for parts that a single byte tells apart. The ports fill the captures with a tagged automaton, where Blood runs its general machine. This is the algorithm, not the language.
- Sorting numbers and keys with a fixed layout (`hsort`, 0.5 to 0.9). Again an algorithm: a radix sort of packed keys.

Where it is slower, and why:

| Reason | Shown by |
|---|---|
| No threads: `task.*` runs two branches in turns, `exec_parallel` starts programs | `hhash` BLAKE3 of 256 MB, `hloc`, `hfd`: the time is 3 to 5 times as far from Blood as the CPU time |
| No instructions of the processor beyond `std.simd`: no table lookup, no shuffle, no carry-less multiplication, no SHA | SHA-256 in Grace takes 7 times Blood's time. `std.crypto` of Grace, which is written in C, takes as long as Blood (`HHASH_STD=1 hhash --sha256`) |
| `str` ends with a NUL and has no length: each `len` counts, each slice is a copy | `strlen` is the largest entry in the profile of `hmd` (11 to 18%), which takes 6 to 9 times Blood's time |
| Values in fields of structs are never freed | The first ports needed up to 1.1 GiB. The present ones keep nearly everything in flat arrays |
| Calls into another module are not inlined | A loop with one such call: 130 µs instead of nothing |
| A store through `Bytes` reads the length again on each round, so the loop is not vectorized | Copying byte by byte: 25 to 28 times Blood |

Much of what looked like Grace was the first draft. The first ports took 2 to 100 times Blood's CPU time; a better structure alone (one flat table for the automaton, positions instead of strings, room reserved once) brought most of them to 1 to 3.

**Overflow:** the specification says that arithmetic is checked. `--release` does not check it; `--checked-arith` does, as Blood does. For whole tools the check costs 4 to 5%. For a loop that only counts it costs up to 11 times, as in Rust, because the loop is not vectorized then.

### Seventeen small functions

The same functions as in [Blood and Rust](blood-vs-rust.md#the-same-work-in-blood-in-plain-rust-and-in-idiomatic-rust), CPU time relative to Blood on an Apple M1, a Neoverse-N2 and an EPYC 9V74. *Plain* has the loops of Blood; *library* uses what Grace offers. Without overflow checks unless it says so.

| Work | Grace, plain | Grace, library | Rust, idiomatic | Why |
|---|---|---|---|---|
| Sort numbers | 0.16, 0.27, 0.18 | the same | 0.21, 0.29, 0.27 | A radix sort in the library |
| Count a byte | 0.99, 1.00, 0.88 | 0.19, 0.11, 0.33 | 1.06, 1.00, 1.02 | With checks the plain loop takes 4.3, 1.8, 11.2 |
| Find a byte that is not there | 1.03, 1.04, 1.98 | 0.02, 0.10, 0.05 | 0.02, 0.12, 0.09 | `memchr` |
| Sum | 0.28, 0.43, 0.33 | 0.23, 0.41, 0.33 | 1.04, 1.00, 0.99 | No check; with it 0.92, 1.01, 0.99 |
| Join four bytes to a number | 0.08, 1.03, 0.19 | 0.10, 1.02, 0.19 | 0.07, 0.20, 0.19 | |
| Copy 1 MiB byte by byte | 26, 25, 28 | 1.07, 0.97, 0.99 | 1.10, 0.94, 0.98 | The length of the destination is read each time |
| `push` in a loop | 6.4, 8.9, 12.9 | 6.2, 8.5, 12.3 | 0.24, 0.44, 0.39 | |
| Append 100 items at a time | 8.0, 7.1, 3.8 | 7.4, 6.9, 3.5 | 0.27, 0.15, 0.10 | |
| Cut a line into texts of 8 bytes | 4.8, 12.5, 7.9 | 4.5, 12.5, 7.8 | 0.27, 0.26, 0.15 | Every text is a block of memory |
| Write `key17=119` 20,000 times | 5.8, 5.7, 6.8 | 3.1, 1.6, 2.5 | 3.9, 2.5, 2.9 | |
| Largest of the numbers | 1.06, 1.01, 0.89 | 6.2, 2.1, 15.7 | 1.10, 0.67, 1.04 | `math.max` is a call |
| Count words in a map | 1.85, 1.09, 1.22 | 1.70, 1.10, 1.23 | 0.85, 0.39, 0.47 | |

The programs are in [`benchmarks/patterns`](../benchmarks/patterns). All three languages gave the same results.

## Programs that compile and are wrong

Each of these passes `grace check` and builds without a word (macOS ARM64). The programs are in [`grace/bugs`](../grace/bugs).

| Program | Expected | Grace 0.2.12 |
|---|---|---|
| [`nomethod`](../grace/bugs/nomethod.grace): a method that does not exist | An error of the compiler | 0 |
| [`bound`](../grace/bugs/bound.grace): a method called through a trait bound | 7 | 0 |
| [`record`](../grace/bugs/record.grace): a record of a number, a text, a bool and a float, returned from a function | `a1` | The program crashes |
| [`consttable`](../grace/bugs/consttable.grace): an element of a constant array | 3 | Stops: index out of bounds |
| [`nested`](../grace/bugs/nested.grace): an element of a vector in a vector | 8 | Stops: index out of bounds |
| [`nul`](../grace/bugs/nul.grace): the length of a text made of 3 bytes with a NUL | 3 | 1 |
| [`field`](../grace/bugs/field.grace): a text in a field of a struct, made and dropped 100, 1,000 and 10,000 times | The same memory | 10, 84, 824 MB |

More that the documentation promises and 0.2.12 does not do: `u64` is `i64` (the largest `u64` divided by 3 is 0), `u8` to `u32` keep larger values in local variables, `extern "C"` is not known to the parser, generic functions refuse numbers and text. The ports work around all of it: flat vectors of
`i64`, masks after each step, tables that are filled at the start, and no generics.

## What we saw of the language

- What works, works well: the compiler answers in milliseconds, takes 3 to 10 seconds for a whole tool, needs only `clang`, and the same source ran on all three systems without a change.
- The prover removes bounds checks in loops over `0..b.len()`, and `requires` moves a check to the caller. Both gave vector loops as good as those of C and Rust.
- Effects in signatures (`with fs.Read`) were no trouble. They show which functions touch files.
- Without a way to call C, everything that the library lacks is out of reach. That decides what can be written more than the language does.

## How this was done

The ports were written by coding agents, up to fifteen at a time, each with a brief, a list of traps that had been confirmed, the conformance harness, and a goal that a second model checked against the record of the session. They passed nearly all cases at the first attempt. What the cases did not show:

- `hfd` and `hbat` passed by imitating `echo`, `cat` and `sh -c` inside of the program, because one sentence of the task forbade starting programs. They start real ones now.
- `hmd`, `hloc`, `hgrep` and `hjq` differed from Blood on random input although all cases passed; `hjq` in 12% of the filters, and it stopped after 91,250 lines, because it kept every value.
- Speed on known workloads said little about speed. See above.

So each result here was built again and tested with inputs that the author of the port had not seen. The same will be needed for a next version: all eleven releases of Grace, up to 0.2.12, came out on the day before this was written.

## Doing it again

```sh
grace/get.sh /tmp/grace                      # the pinned compiler, checked
grace/build.sh /tmp/grace/grace /tmp/ports   # all ports, without and with checks
scripts/build-blood.sh .blood && cargo build --release
HEME_BLOOD_BIN=$PWD/.blood/bin target/release/heme-conformance --live --heme-dir /tmp/ports/on hsed
clang -O2 grace/bench/launch.c -o /tmp/launch
grace/bench/run.py --blood .blood/bin --heme target/release --grace /tmp/ports --launch /tmp/launch --out hsed.json hsed
```

`grace/bench/summary.py` writes the tables and the chart. All numbers come from machines of GitHub Actions, those for macOS as well. A process inherits the peak memory of the one that starts it, so `launch.c` stands between Python and the programs; without it Linux reported 10 MiB for each small program.
