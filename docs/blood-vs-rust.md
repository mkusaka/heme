# Blood and Rust, as seen from this port

What porting 20 programs from [Blood](https://github.com/anomalyco/blood) v0.0.23 and v0.0.25 to Rust has shown about the two languages: what each can express, how each uses memory and the system, which one tends to be faster at what, and what the Rust side needed to catch up.

This is a log. It grows with the port; see [Adding to this file](#adding-to-this-file). [Blood, Rust and Grace](blood-rust-grace.md) compares both with a third language.

- Ratios are Heme divided by Blood, so below 1 is better for Heme. "Instructions" and "memory" are retired instructions and peak resident memory of the whole process, on macOS ARM64 unless a line says otherwise.
- The machine was busy during nearly all measurements. Instructions and memory are fairly stable then, times are not. Nothing here is a published benchmark.
- **[main]** marks what the code in this repository does. **[converted]** marks results of the versions that are translated from Blood's source by a program and are not all in this repository yet.
- *Likely* marks an explanation that fits the numbers but was not proven by an experiment.

## In short

1. **The languages are close.** Both compile ahead of time through LLVM, check ownership at compile time, have no garbage collector, and check bounds. With the same algorithm, most programs land within 10 % of each other in instructions.
2. **A line-by-line translation soon gives the right output, but not the same speed.** The same source gave up to 7.7 times the instructions, for [ten reasons](#why-a-plain-translation-is-not-as-fast): what each compiler proves and inlines, what `push` and `str` mean, copies that the converter adds, and parts that had not been translated.
3. **Almost all of it can be removed, with little `unsafe`.** What remains is small and specific: bounds checks in a few loops, and the fixed cost of starting a program that uses Rust's standard library.
4. **System calls are the same**, once the same steps are ported. See the counts [below](#system-calls).

## Why a plain translation is not as fast

This is the question that took most of the work. The converter writes Rust that does the same steps in the same order as the Blood source, and the output of the programs was right almost at once. The speed was not: the first converted `hsd` needed up to **7.7 times** the instructions of Blood, and 55 of its 128 measured cases were more than 10 % above it. The same source text gives different machine code, for the reasons below.

| Reason | Largest effect seen | Whose fault |
|---|---|---|
| [1. A loop is not recognized as a block copy](#1-a-loop-is-not-recognized-as-a-block-copy) | 7.7 times | Compiler |
| [2. Each vector load keeps its own bounds check](#2-each-vector-load-keeps-its-own-bounds-check) | 57 instructions a round instead of 39 | Compiler |
| [3. The limit that Blood proves is lost](#3-the-limit-that-blood-proves-is-lost) | 1.13 times | Compiler |
| [4. A hint is not an order: inlining](#4-a-hint-is-not-an-order-inlining) | 2.2 million calls in one search | Compiler |
| [5. Too much is inlined](#5-too-much-is-inlined) | 1.22 times | Compiler |
| [6. A value is built only to be taken apart](#6-a-value-is-built-only-to-be-taken-apart) | 1.66 times | Compiler and our wording |
| [7. The obvious library function is another function](#7-the-obvious-library-function-is-another-function) | 3.2 times | Library |
| [8. Memory is asked for more often, and in other sizes](#8-memory-is-asked-for-more-often-and-in-other-sizes) | 1.46 times; 1.9 times the memory | Library |
| [9. The converter copies where Blood hands on](#9-the-converter-copies-where-blood-hands-on) | 1.6 times | Converter |
| [10. A part was not translated at all](#10-a-part-was-not-translated-at-all) | 5.3 times | Us |

### 1. A loop is not recognized as a block copy

`std.slice.copy_from` in Blood is a plain loop, four items a round. Blood's compiler turns it into one bulk copy. The translation, word for word:

```rust
while i <= end4 {
    dst[i as usize] = src[i as usize];
    dst[i.wrapping_add(1) as usize] = src[i.wrapping_add(1) as usize];
    // ... two more
    i = i.wrapping_add(4);
}
```

Rust does the same **when the function stands alone**. Inside a caller that passes parts of slices, the bounds checks stay, and the loop copies single bytes. We saw it only in the disassembly of the real `hsd`; the test function was fast.

```rust
let n = dst.len().min(src.len());
dst[..n].copy_from_slice(&src[..n]);
```

Effect on `hsd`: cases above 1.10 from 55 to 13, the largest from 7.72 to 1.24 (another version of the runtime came with it). `copy_within` had the same shape: 12.8 instructions for each byte became 0.19. **[converted]**

### 2. Each vector load keeps its own bounds check

A search loads four vectors of 32 bytes in each round. Blood's compiler proves that all of them lie inside the slice. Rust checks each one, although the arithmetic of the round is identical: 57 instructions against 39, or 1.29 times for a short search in `hawk`.

```rust
// before: a check for each load
let a = U8x32::load(d, at);
let b = U8x32::load(d, at + 32);
// after: one check for the round
let w: &[_; 128] = rt::window(d, at);
let a = U8x32::load(w, 0);
let b = U8x32::load(w, 32);
```

- The converter does this by a rule (`window.py`), and only where nothing between the loads writes or can stop. So the program still stops at the same point, with the same work done.
- We did not remove checks with `unsafe`.
- The check itself was made cheaper, too: `&d[at..at + n]` also has to test that `at + n` does not wrap. `len < n || at > len - n` is one comparison for each round, because `len - n` does not change **[main]**.
- Effect on `hsd`: cases above 1.10 from 11 to 6; look-ahead patterns from 1.11–1.22 to 1.08–1.09 **[converted]**.

### 3. The limit that Blood proves is lost

The scorer of `hfzf` works on two rows that swap roles. Blood compares the limit `wlim` with the lengths once and drops the checks in the loop. In the translation the row is chosen again for every column, and Rust cannot connect that choice with the comparison.

```rust
// before, for every column
let pk = if use_ab { ra_s[k as usize] } else { rb_s[k as usize] };
// after: once for the row, cut to the limit
let (prev, cur) = if use_ab {
    (&ra_s[..wlim as usize], &mut rb_s[..wlim as usize])
} else {
    (&rb_s[..wlim as usize], &mut ra_s[..wlim as usize])
};
```

1.13 times became 1.06 **[converted]**. The pattern to remember: **a comparison helps rustc only when it is part of the slice.** Cut the slice, then index.

A comparison in front of the access is not enough even when it says the same. `hsd` asks for 64 free bytes and then stores 32:

```rust
// before: the condition proves both stores, and each is checked again
if gap <= 32 && wp <= dst.len() && dst.len() - wp >= 64 {
    v.store(dst, wp);
    rv.store(dst, wp + gap);
// after: the part is cut out first, and no check is left
    let to = &mut dst[wp..][..64];
    v.store(to, 0);
    rv.store(to, gap);
```

The condition is `len - at >= 64`, the check of the store is `at <= len - 32`. rustc does not derive one from the other. That was about 6
instructions for each of 750,000 replacements: 1.12 to 1.16 times became 1.01 to 1.02 **[converted]**. A check that joins both ways of
writing it (`(len < n || at > len - n) && (at > len || len - at < n)`) lost the first check but not the second, and changed the mean of
128 cases by less than 0.1 %, so we did not keep it.

### 4. A hint is not an order: inlining

`hgrep -U` needed 305 M instructions, Blood 237 M. The vector loops of both were nearly the same machine code. The function that checks a candidate was marked `@inline` in Blood, where it is inlined, and `#[inline]` in Rust, where it was not. Every candidate cost a call and a dozen saved registers, 2.2 million times.

`#[inline(always)]` on this one function, and a small struct passed by reference instead of by copy: **217 M**, below Blood **[main]**.

A closure is a function of its own, and `#[inline(always)]` on the function around it does not reach it. The converter wrapped bodies with a condition on their result into closures. `find_byte` in the SQL engine thus cost a call for each search, with its arguments in memory: a script of comments 1.24 → 0.98 **[main]**.

Whether a loop that writes one byte at a time becomes a loop of 64 bytes may change with code in another file. In the SQL engine, `for i in 0..n { page[i] = 0 }` was fast until its files came from another crate. Then the same source wrote single bytes: building an FTS5 index 1.05, `REINDEX` 1.03 against the version before. `page[..n].fill(0)` does not depend on it. No function had changed by its source or its name in the profile, only its length in the symbol table **[main]**.

The same again in the search for text that is not ASCII: the function that finds the length of a UTF-8 character is `@inline` in Blood and
stayed a call in Rust, once for each character. `hsd` with `語.` on 3 MB of such text: 1.21 times became 1.09 **[converted]**. The input
showed where to look: without a single match the search was just as slow, and on ASCII text it was faster than Blood.

The compiler can also undo the repair. In hjq a check of how deep a value is nested calls itself for each value. Looking at the kind of the value first avoids most calls, but as plain code it changed nothing: rustc had turned it back into the old recursion. With `#[inline(always)]` on the first look, 9 of 27 cases above 1.10 became 2 **[converted]**. Check in the machine code that a repair is there before calling it useless.

### 5. Too much is inlined

The opposite happened in the virtual machine of `hawk`. Blood keeps the functions behind the instructions (`vm_op_*`) apart. rustc put most of them into the main loop, which became one huge function that kept working out the same values again.

`#[inline(never)]` on 33 functions: calls 1.22 → 1.03, `while` 1.19 → 0.99, `for` 1.14 → 1.04 **[converted]**. Look at how Blood's binary is divided before guessing.

A related case: a function with a postcondition (`ensures`) was first translated as a closure plus a check. As a plain block, reading records by blank lines went from 1.13 to 1.02.

### 6. A value is built only to be taken apart

Sorting reversed numbers took 1.66 times the instructions. We first blamed bounds checks and "fixed" them, with no effect. The disassembly showed that the result of a comparison was turned into an `Ordering` and then tested again.

```rust
// before
for i in 1..xs.len() as u64 {
    let o = cmp(&xs[i.wrapping_sub(1) as usize], &xs[i as usize]);
    if matches!(o, Ordering::Greater) { /* ... */ }
// after
for [a, b] in xs.array_windows() {
    let o = cmp(a, b);
    if o.is_gt() { /* ... */ }
```

Together with `xs.reverse()` for a loop that swaps from both ends: reversed 1.66 → 0.98, sorted 1.31 → 1.09 **[converted]**. The same kind of leftover costs `\w+` in the regex engine two instructions for each byte (15 against 13).

**A choice becomes a branch.** `if neg { zero - x } else { zero + x }` is a conditional move in Blood's program and a jump in ours. The sign of random numbers cannot be guessed, so `hsort -n` took 1.08 to 1.15 times as long as Blood
on x86-64 and 1.04 to 1.09 on ARM64. The count of instructions does not show it. `std::hint::select_unpredictable` says what is meant: 0.99 to 1.02 times **[main]**.

### 7. The obvious library function is another function

A converter wants to write idiomatic Rust. Each of these has the same result and another cost:

| Blood | First translation | Cost | Now |
|---|---|---|---|
| Text with `$name` in it | `format!` | 3.2 times the instructions | The length is worked out first, one allocation: 1.2 times |
| A choice between two constant texts, and a short text with values in it | `"e+".to_string()` and `format!`, each with an allocation | Numbers such as `1.5e+200` in SQL: 1.38 | `&str`, and an inline string: 1.01 |
| `std.bytes.eq` | `==`, which calls `memcmp` | `hdiff` on equal files: 1.14 to 1.24 | Blood's function, translated |
| A short append after the room was checked | `Vec::extend_from_slice`: checks again and calls `memcpy` | `hdiff -Z`: 1.10 to 1.13 | One check; up to 32 bytes are two overlapping loads and stores |
| `find_byte` over 256 bytes a round | Our stand-in, which looked at single bytes | Printing long text in SQL: 1.38 | Blood's search, or `memchr` |
| Bytes that become text | `std::str::from_utf8`, sometimes for bytes that were just checked | Text that is not ASCII in `hjq`: `-R` 1.60, `-Rs` 1.96, `--rawfile` 2.06 | Blood's check with vectors, and none where the line before proves it: 1.02, 1.05, 1.06 **[converted, under review]** |
| Lane selection | Code that rustc did not turn into vector instructions | `upper()` on long text in SQL: 2.64 | NEON and SSE2 instructions: 0.97 |

### 8. Memory is asked for more often, and in other sizes

Nothing in the source shows this, because it is what `push` and `str` mean in each language. See [Memory](#memory) for the rules.

| Difference | Effect | Fix |
|---|---|---|
| `Vec` doubles from what it has; Blood goes to the next power of two and fills its size class | `htoml`: 29 of 410 cases above 1.20 in memory | `push` with Blood's growth: 0 cases |
| `reserve(1)` gives a new list room for 4 items; Blood gives 1 | SQL rows, one list each: the main part of the difference in memory | `reserve_exact` |
| `reserve_exact` before every group of items copies the list once for each group. Blood's `reserve` is exact only for a list without a block; the compiler doubles any other, which the source of the library does not show | `hdu -f` with 8,000 directories: 1.79 times the instructions, and 2.57 times the memory on macOS, which keeps the freed blocks | The larger of the request and twice the block: 0.91 and 1.01 |
| A block that grows is copied whole, with the part that was never used | `htoml` on lock files: 1.92 times the memory | Copy only the items |
| Small blocks go to `malloc` and `free` each time. Blood's code asks for many, since they are cheap there; a faithful port of that code is slower than a careless one | `hjq`: worst cases 1.38 to 1.46. SQL engine: `printf` 1.13, scanning JSON 1.13 | Blood's allocator for small blocks: 0.98 to 1.19 **[converted]**; 0.83 and 0.84 **[main]** |
| A `Vec<u8>` starts with what the first piece needs, Blood's `Bytes` with 64 bytes. A text of two pieces is allocated twice | SQL: `a \|\| b` on columns 1.11 to 1.19 | Blood's growth: 0.84 to 0.89 |
| Every short string is a block | `hsed`: 47 of 476 cases above 1.10 | Text of up to 23 bytes inside the value: 40 cases |
| Zeroed lists are written at once | `hsort -nu`: 1.27 times the memory | Ask for zeroed pages; no case is above 1.14 since |

### 9. The converter copies where Blood hands on

Both languages move values. The converter has to decide whether a value is still needed, and when it is not sure, it writes `.clone()`. If it is wrong in that direction, everything works and is slow.

- `hbat --hyperlink`: a fixed text was cloned for every byte of output. 1.6 → 0.97.
- `hjq`, `add` over strings: the text so far was copied for each item, because a later variable had the same name.
- `hdu`: the whole tree was copied when the interactive screen opened and closed.

- SQL engine: a table of decoded fields, 648 bytes, was `Copy` and went by value to 28 functions, some of them once for each row. Blood passes such structures by reference without saying so. `ORDER BY` without a limit: 1.10 to 1.23 → 0.90 to 0.96. The lint `clippy::large_types_passed_by_value` finds them, if `avoid-breaking-exported-api` is off; it named 253 places. After the parameters were changed by a script, the compiler's own suggestions repaired the calls **[main]**.

No test and no type check can see this. We wrote a program that lists every copy in the Rust that has no `.clone()` in the Blood source.

### 10. A part was not translated at all

The largest gaps that remained were in places we had called "the same".

| What we had | Effect | After translating it |
|---|---|---|
| `ruzstd` and `flate2` for `hgrep -z` | zstd 3.11, gzip 1.69 on 240 MB | 1.06 and 1.08 **[converted]** |
| `rayon` in `hsort` | 77 ms on a busy machine, Blood 44 ms | 46 ms with a pool like Blood's **[main]** |
| New threads for every batch in `hgrep` | 15.7 billion instructions, Blood 12.7 | 12.5 with threads that stay |
| Rows of `hdiff -y` written one at a time | 1.4 times the CPU time | Whole blocks of 256 KiB, as Blood |
| Our own code to read an environment variable | Starting children: 5.31 | 1.09 **[converted]** |
| JSON strings in SQL, checked one byte at a time; Blood checks 16, 32 or 128 | `json_quote` on long text 2.32, `json_object` 2.48 | 0.93 and 1.15, 0.89 and 0.86 with Blood's allocator **[main]** |
| `std::str::from_utf8` in `LIKE` | `LIKE '%москва%'` on long text 1.32 | 0.91 **[main]** |
| An insert into the hash map searched twice; Blood settles most with one look at eight slots | not measured alone | Blood's `put` and `get` **[main]** |
| Rust's `parse`, `sort_unstable` and `replace` | alone 1.58 to 2.37, up to 1.96, and 2.74 | 0.90 to 0.98, 0.73 to 1.23, and 1.30 with Blood's allocator **[main]** |
| `HashMap` for heading ids in `hmd` | 22 MiB, Blood 16 MiB | 15 MiB with the layout of `std.Map` **[main]** |

"It has the same output" and "it is the same algorithm" are different claims. Tests check only the first.

**How to find the rest.** For the SQL engine we translated Blood's source again with the converter and compared each function with ours, token by token, without what is only notation. Of 580 functions with a fast path, vectors, or a capacity, 416 were equal at once. Reading the others showed 91 that differ only in notation, 33 with the same steps in another form, and 40 that lacked something, nearly always the growth of a buffer. Nearly all that was missing was in functions of the standard library, where a call to Rust's library had looked like a harmless replacement. Such a comparison does not see types or copies; those need a search of their own. It also missed one thing in a part that had been written by hand from the start, the room that the hash map reserves when it grows; we found it later, with the converter's version of that file beside ours.

### How we found the causes

1. **Run every option, not the famous ones, and with every kind of input.** The first measurements covered a few typical commands and looked fine. Sweeps of 100 to 700 commands for each tool found the rest. Even they missed cases of twice the instructions, because their input was ASCII.
2. **Compare instructions, and repeat** what looks slow 9 to 25 times, alternating with Blood.
3. **Find the function** with a profile of a build that has symbols.
4. **Read both disassemblies side by side.** Several of our first explanations were wrong (sorting, `hgrep -U`, the start of `hsort`).
5. **Change one thing and measure the real program.** The slow copy loop was fast in a test of its own.
6. **Turn the fix into a rule of the converter** where possible. The same loop is in many tools.

### What is left when all of this is done

On average the converted tools need fewer instructions than Blood: `hsort` 0.96 and `hcsv` 0.94 (medians), `hmd` 0.89 (median), `hsed` 0.92, `hjq` 0.94, `htoml` 0.91, `hsqlite` 0.87 (means). What stays above 1.10 is mostly the [start of the program](#startup) in runs of a few milliseconds, and single loops of the kinds 2, 3 and 6.

## When the checked program is translated instead of the source

`blood2rs convert` translates what Blood's compiler hands to its LLVM backend: basic blocks, registers and slots, std included. The result does the same
work as the original, and still needed more instructions. Switchblade v0.1.25, `--bench-json --demo`, macOS on ARM64, 2027-01-02, medians, before the last
step of item 1:

| | Blood | Rust | |
| --- | ---: | ---: | ---: |
| `malloc` / `calloc` / `free` / `mmap` calls of the program | 1,838 / 17 / 5,955 / 14 | the same | 1.00 |
| system calls (Unix + Mach) | 4,711 | 4,703 | 1.00 |
| page faults, peak memory | 5,841, 59 MB | 5,919, 59 MB | 1.01 |
| `realloc` calls | 557 | 1,019 | 1.83 |
| bytes through `memmove` | 53 MB | 183 MB | 3.4 |
| retired instructions | 1,786 M | 2,399 M | 1.34 |
| user time / system time | 160 / 45 ms | 214 / 46 ms | 1.34 / 1.04 |

So neither the algorithm nor the system differs; the code does. In the order of what they cost, as far as we could measure it:

1. **Control flow as a state machine.** Blocks jump anywhere, Rust has no `goto`. The simple answer, `loop { match block { ... } }`, turns each jump into a
   store, a bounds check, a table load and an indirect branch, and hides the loops from LLVM: no vectorization, no hoisting. In the
   round of changes that wrote one 384-block function with labelled `loop`s and blocks, file search went from 5.0 to 1.2 times Blood's time.
   After that the three hot search functions needed 59 ms against 56, but 1,522 of 17,369 functions still had the state machine, and 30% of the program's
   time was spent inside them. All 1,522 have reducible control flow, so one construction from the dominator tree (N. Ramsey, "Beyond Relooper", ICFP 2022)
   can write each of them as nested blocks and loops. With it, and with item 3 in the same round, the program needs 1,945 M instructions (1.09 times Blood's)
   and 173 ms of user time (1.06); the calculator went from 3.6 to 1.1 times Blood's time. The executable shrank from 31.5 to 25.7 MB and `rustc` needed
   828 s of processor time instead of 1,345.
2. **Values built somewhere else first.** Blood's backend decides for each value where it lives (`compiler/llvm/home/solve.blood`): borrowed in place, built in the
   caller's result, in a field, or in the free slot of a growing list. Without that step each value goes through a local. In `Vec.insert_top_k` a
   640-byte element was even copied for a comparison that read the original: 141,000 copies, 86 MB. We estimate this as a few percent of the additional instructions.
3. **List literals.** Blood reserves room for all elements of `[a, b, ...]` at once. Pushing them one by one caused all of the additional `realloc` calls:
   with the same reservation, the number and the bytes of `malloc`, `calloc`, `realloc` and `free` are equal to the original's.

What is left is item 2: 182 MB through `memmove` against 53 MB, 1.08 times the instructions, and the largest differences where whole rows and frames are
passed on (encoding a frame 1.3 times Blood's time, showing the window 1.4).

Attribution needs care. A profile by `SIGPROF` or `SIGVTALRM` blamed the first write to each new page, because signals arrive when the thread enters the kernel;
a second thread that stops the first one and reads its program counter did not. Instruction counts are steady on a busy machine, times are not:
one series of 5 runs showed emoji search at 3.1 times Blood's time, 15 alternating runs at 1.6.

## The same work in Blood, in plain Rust and in idiomatic Rust

Seventeen small functions, each written three times. *Plain* is the Blood text in the syntax of Rust, which is what the converter writes without its rules. *Idiomatic* is what somebody who knows the library would write. The numbers are times relative to Blood, first on an Intel Xeon Platinum 8573C (x86-64-v3), then on a Neoverse-N2 (ARM64): below 1 is faster than Blood.

| Work | Plain | Idiomatic | Why |
|---|---|---|---|
| Count a byte | 11.7, 1.8 | 4.5, 1.4 with `filter().count()`; 1.0, 1.0 with `wrapping_add` | Rust checks the counter for overflow. That check is a second way out of the loop, and LLVM does not vectorize it. Blood proves that the counter cannot overflow and leaves the check out. `count()` of the library is compiled with the checks of the program |
| Join four bytes to a number | 1.3, 1.9 | 0.26, 0.21 with `as_chunks` and `from_le_bytes` | Blood sees one load of four bytes. Plain Rust keeps four bounds checks and shuffles single bytes; whole chunks have no checks and are vectorized |
| `push` in a loop | 2.6, 1.2 | 0.65, 0.44 with `(0..n).collect()` | Rust writes the length back to memory after every item, Blood keeps it in a register. `collect` knows the length, asks for memory once, and is vectorized. How much of the 2.6 is the growing of the list was not separated |
| Append 100 items at a time | 1.3, 1.6 | 0.17, 0.15 with `extend` | As above; and Blood's compiler doubles the room in `reserve`, while the function of its library that the plain text names is exact ([reason 8](#8-memory-is-asked-for-more-often-and-in-other-sizes)) |
| Cut a line into texts of 8 bytes | 5.3, 8.9 | 0.17, 0.24 with `&str` | A short `str` of Blood lives inside the value. `String` asks for memory each time; a borrowed part needs none |
| Write `key17=119` 20,000 times | 3.3, 2.8 | 3.8, 2.5 with `writeln!` | Blood writes the digits in place. `to_string` makes a `String` for each number, and `writeln!` goes through the machinery for formats. Here the idiom does not help; `heme-rt` has a function of its own |
| Copy 1 MiB byte by byte | 1.2, 1.0 | 0.98, 0.90 with `copy_from_slice` | All three are block copies. Longer loops with more in them are not recognized in Rust ([reason 1](#1-a-loop-is-not-recognized-as-a-block-copy)) |
| Find a byte that is not there | 1.0, 1.0 | 0.11, 0.12 with chunks of 64 | Neither compiler vectorizes a loop that may leave early. Blood's `find_byte` takes 0.05 and 0.10; so does the crate `memchr`, *likely* |
| Is it sorted? | 1.0, 1.0 | 0.33, 0.49 with `is_sorted` | The same: the library compares in blocks |
| Largest of the numbers | 1.0, 0.67 | 1.0, 0.69 with `max` | Both are vectorized. On ARM64 Rust's loop takes eight numbers a round and Blood's four |
| Sign from the data, smallest and largest | 1.0, 1.1 | 1.0, 0.71 with `select_unpredictable` | On ARM64 the hint keeps LLVM from vectorizing, and that is the faster way: NEON has no multiplication of 64-bit numbers, so the vector loop takes them out one by one |
| Sum | 1.0, 1.0 | 1.0, 1.0 with `sum` | All three check for overflow, also Blood's: a sum of any numbers can overflow |
| Product of two lists, wrapping | 1.0, 1.0 | 1.0, 1.0 with `zip` | The same machine code |
| Count characters above ASCII | 0.36, 0.47 | 0.11, 0.34 on the bytes | Blood calls a function for every character that is not ASCII. Rust's `chars` is inlined |
| Count words in a map | 1.0, 1.0 | 0.46, 0.39 with `entry` and `&str` | The idiom looks up once and copies no word |
| Sort numbers | 0.41, 0.42 | 0.27, 0.27 with `sort_unstable` | Other algorithms: driftsort and ipnsort of Rust against what `sort` of Blood's `Vec` does |
| Pass 256 bytes by value through 20 calls | 0.91, 0.99 | 0.91, 0.99 by reference | Both compilers pass the address of a large value that nobody changes |

What to take from it:

- **Checks cost little by themselves and much by what they prevent.** With `-C overflow-checks=off` all ways of counting take 1.0, and the sum 0.35 and 0.36. Copying, `is_sorted` and `chars` were measured without the checks as well and gained nothing.
- **Wrap only where you can say why nothing overflows.** A counter that goes up by at most one for each byte of a slice is such a case.
- **Idiomatic is not always faster.** `filter().count()`, `writeln!` and, on x86-64, `select_unpredictable` do not help. Where the library has the whole operation (`extend`, `is_sorted`, `copy_from_slice`, `sort_unstable`), it wins clearly.
- **The largest effects are not in the compiler.** They come from memory that is not asked for (`&str`, `collect`) and from another algorithm.

In the tools the first case hardly occurs. We searched the machine code of all 20 programs (x86-64-v3) for innermost loops that only add up, with a check for overflow and without vectors: 43 are left. The busiest add up the lengths of terms in the full-text index and the widths of a few table columns in `hmd`. None is a long count, because Blood's source writes those with vectors or marks them `@overflow(wrap)`, which the converter carries over.

The programs are in `benchmarks/patterns/`. `run.py` builds both, compares their results, and measures them in turns; `--loops` shows the machine code of the innermost loops, `--checks off` leaves out the checks for overflow:

```sh
scripts/build-blood.sh .blood hwc     # leaves the compiler in .blood/toolchain
python3 benchmarks/patterns/run.py .blood/toolchain/blood -k 'count|sum' --cpu x86-64-v3
```

### A mask that is used twice, on ARM64

`replace` in SQL takes Blood about five times as long as Heme on ARM64, see [hsqlite](tools/hsqlite.md#replace-on-long-text). The cause can be reproduced with the inner step of `find_pair_slice` alone (`scan_pair128` in `std/bytes/ops.blood`), which compares 128 bytes, asks whether any of them matched, and then takes the positions from the same masks:

```
let h0: simd<bool, 32> = pair_eq32(a, b, at, c1, c2);              // and h1, h2, h3
if ((h0 | h1) | (h2 | h3)).bitmask() != 0u32 {
    let lo: u64 = h0.bitmask().to_u64() | (h1.bitmask().to_u64() << 32u64);
```

Blood's compiler writes `bitmask()` with a conversion of all 32 lanes to single bits and back, before it splits them into two halves of 16. When a mask comes from an `and` of two comparisons and has another use, LLVM keeps it as a `<32 x i1>`. NEON has no register for that, so every lane goes through a general register. x86-64 has an instruction that makes bits of a comparison (`pmovmskb`) and is not affected. This was reported to Blood by others as [#8569](https://github.com/anomalyco/blood/issues/8569) for v0.0.23, with a repair: split first, then convert each half. It was open on 2026-12-29, and the function that writes the conversion was unchanged in v0.0.25 and on the branch `dev`.

| The same function, Blood v0.0.25, macOS ARM64 | `umov` | `mov v.b[i], w` |
|---|---:|---:|
| Each mask used twice, as in `std` | 128 | 180 |
| Used twice, but all before the branch | 128 | 180 |
| Used once: turned into numbers, and the numbers compared with 0 | 0 | 0 |

128 is four masks of 32 lanes. `heme-simd` calls the NEON instructions itself and keeps a mask as bytes, all ones or all zeros, so it has no `i1` that LLVM could keep.

## Expressiveness

### What Blood says directly and Rust needs more for

| Blood | In Rust | What it meant for the port |
|---|---|---|
| **No lifetimes to write.** The checker works out what a result may point into, for each function | Lifetimes in signatures and types | Mechanical translation has to invent them, or copy, or hold a borrow with a small `unsafe` |
| **A `mut` call conflicts only with the fields it can change.** A view of `g.name` survives `advance(mut g)` if that changes only `g.score` | `&mut g` borrows all of `g` | Split borrows, pass fields one by one, look a place up again, or share with `Arc`. The SQL engine keeps its catalog in an `Arc` because Blood lends it while the session is edited |
| **A place may be empty for a while:** move `p.a` out, put a value back | `mem::take`, `mem::replace`, `Option` | Small, but frequent |
| **Services:** a function names what it needs (`needs { std.sys.Fs }`), and a test replaces it with `provide` | Traits as parameters, or a layer that is looked up at run time | The largest structural difference. The converted runtime keeps the set of functions in scope for each thread and restores it on drop |
| **Failures in the signature** (`fails { A, B }`), joined automatically by `?` | An `enum` for each combination, or a boxed error | The converter writes `OneOf2` to `OneOf7`, with the errors sorted by name |
| **`defer` and `errdefer`** | Guards with `Drop`, or a labelled block | A closure is not enough: `return`, `break` and `?` must be able to leave it |
| **Overflow stops the program in release builds too** | Off in release by default | `overflow-checks = true` for every converted package. Without it a program that stops in Blood would go on with a wrong number |
| **Contracts:** `requires`, `ensures`, `where` on a type. Blood's compiler also uses them to remove checks | `assert!`, which the optimizer may use | See [reason 3](#3-the-limit-that-blood-proves-is-lost) |
| **Limits in tests:** `@budget(max_heap_allocs, max_steps)` | A counting allocator; no counter of steps | Steps are measured as instructions. That needs care: the count of macOS includes the kernel's work for a page fault, about 6,000 instructions each |
| **A `str` may hold bytes that are not UTF-8.** `std` puts the words of a command line and of the environment into a `str` without a check (`os_word`) and hands the same bytes to `posix_spawn` | A `str` must be UTF-8, and code may rely on it | The converted runtime carries such words in an escaped form with a mark that is random for each process, and turns them back at the system call. In 46 commands with such arguments and file names, `hsed` and `hfd` gave the same output, errors and exit codes as Blood **[converted]** |
| **Property tests and a deterministic scheduler are built in** | Crates, or code of our own | Ported, with the same seeds and the same inputs |

### What Rust says directly and Blood does not (v0.0.23)

| Rust | Blood |
|---|---|
| Closures with captures can be stored and returned | They can only be passed straight to a call |
| Trait objects (`dyn`) | Refused; use an `enum`, a generic, or a service |
| Operators can be defined for own types | Only `==`, `!=` and the order comparisons, by traits |
| Reference counting for ordinary values (`Rc`) is common and cheap | One owner is the normal case; a second one is a deep `clone` |
| `unsafe` marks exactly the lines a reviewer must read | Comparable code is spread over intrinsics of the trusted library |
| Crates for nearly everything | A large library in one repository |

### How much `unsafe` it took

About 440 blocks with 1,000 lines inside, 0.25 % of the code **[main]**. In the converted version the translated logic has next to none: the regex engine, 50,000 lines, has 0. It gathers in the parts that Blood keeps in its trusted library: system calls, vector loads, the text type, the allocator, and shared memory.

### How easy it was to write

- **Reading Blood as a Rust programmer is easy.** Structs, enums, `match`, generics, traits and ownership carry over almost word for word.
- **Easier in Blood:** code that keeps views into a buffer while it changes something else, replacing the file system or the clock in a test, passing on failures.
- **Easier in Rust:** sharing data instead of copying it, storing callbacks, and checking the result. Miri, ThreadSanitizer, clippy and nextest found things that tests did not. A rule of the converter that made a function call itself for ever was found by a test, and rustc had been warning about it.
- **A translation that compiles is not yet right.** Mistakes that no compiler reports were the main danger: a dropped type argument that turns a number into `i32`, an ignored failure of a callback, a condition that was folded away. We compare conditions, constants, arguments and the compilers' intermediate code of both sides, function by function.
- **An extra copy is invisible.** The result is right and every test passes. It takes a tool that lists what Rust clones and Blood does not.

## Memory

| | Blood | Rust | Consequence |
|---|---|---|---|
| Short strings | `str` is 24 bytes and holds up to 23 bytes itself | `String` is 24 bytes and always allocates | Many small allocations. Fixed with an inline type |
| Growth of a list | Asks for the whole size class and uses the rest of the block. For 80-byte values the observed capacities are 4, 9, 19, 38 | `Vec` doubles: 4, 8, 16, 32 | 9 values take room for 16 in Rust |
| Small blocks | An allocator of its own: slabs for up to 64 bytes, lists of free blocks for each thread | `malloc` and `free` of the system | Matters only for programs that allocate all the time, such as a JSON tree |
| Large blocks on macOS | Above 2 MiB a changed size is copied to a new block | `realloc` in place; after `free` the pages are not used again by blocks of another size | One SQL join, repeated 64 times: 456 MB with Rust's default, 31 MB in Blood, 26 MB with `heme-alloc` **[main]** |
| Large blocks on Linux | `mallopt` keeps blocks of up to 32 MiB on the heap | glibc's defaults | Ported in `heme-alloc`; its effect has not been measured |
| Sharing | Copies | `Rc`, `Arc` | Rust can be far smaller. Grouping JSON rows: 183 MiB against 389 MiB, because rows are shared (hjq **[main]**, written by hand) |

Peak memory is lower in Heme in most cases: 0.80 to 0.97 on average for hsqlite, hcsv, hjq, htoml and hsort **[converted]**.

## System calls

Counted with `strace -f -c` in a Linux ARM64 VM (kernel 6.12), one run each, on 2026-12-27. Heme is the **[converted]** version. Child processes and the dynamic loader are included. The Blood programs were built from the compiler's own intermediate code and linked in the VM.

| Command | Blood | Heme |
|---|---:|---:|
| `sort --version` | 57 | 54 |
| `sort`, 5 lines | 107 | 107 |
| `sort --parallel=1`, 400,000 lines | 144 | 139 |
| `sort`, 400,000 lines, several threads | 567 | 310 |
| `sed s/ERROR/E/`, 5 lines | 56 | 53 |
| `sed s/ERROR/E/`, 400,000 lines | 137 | 135 |
| `bat`, 3 lines | 67 | 68 |
| `bat`, 20,000 lines | 150 | 153 |
| `csv count`, 4 rows | 56 | 59 |
| `sd -p`, 400,000 lines | 72 | 69 |
| `fd -j1`, 201 directories | 876 | 876 |
| `fd`, 201 directories, several threads | 1,176 | 991 |
| `fd -x true`, 20 files | 2,965 | 2,939 |

- **On one thread the calls are the same** to within a handful. `write` and `getdents64` match exactly, `read` and `openat` differ by one to three.
- **The difference at the start is a few calls:** Rust maps `libgcc_s` and asks for the state of descriptors 0 to 2; Blood sets more signal handlers.
- **With threads Heme makes fewer calls here**, mostly `futex` and reads. This is the part that is not translated: Heme's pool of threads is written by hand. The number changes from run to run, so take the direction, not the size.
- The count was not taken on macOS.

Choices that mattered more than the language:

- **`getattrlistbulk` on macOS** returns names and metadata in one call. It saves about a fifth of the system time when a search needs metadata, and costs more when it does not. hfd uses it exactly there, as Blood does.
- **The end-of-directory flag** that macOS leaves in the buffer saves the last, empty read of every directory.
- **`mmap` or `read`:** hhash reads 256 KiB at a time where Blood maps the file: 2 MB of memory instead of 258 MB at the same CPU time (within 3 %).
- **Closed standard streams:** Rust's standard library fills closed descriptors 0 to 2 at the start. Blood left them free up to v0.0.23, and the next file that was opened got the number: `sed 'w out' >&-` wrote its output into `out`, and `bsqlite` could damage its database. Since v0.0.25 its compiler puts `/dev/null` there as well.

## Who tends to win

### Rust tends to be ahead

| When | Example | Why |
|---|---|---|
| Values can be shared instead of copied | hjq grouping rows: 0.61 instructions, half the memory **[main]** | Reference counts |
| A mature crate has a better algorithm | `regex-automata` against Blood's DFA design: 530 M instead of 1,271 M instructions for one search. We gave this up to follow Blood's behavior | The engine, not the language |
| General compute loops with the same algorithm | SQL engine: 0.85 instructions and 0.78 memory over 75 workloads **[main]**. hmd: 0.89 (median) **[converted]** | Not analysed. *Likely* code generation and layout |
| Older processors | The default build runs on every x86-64 | Blood builds for x86-64-v3. The price: without AVX2 Heme is slower than Blood on newer machines, see [Processors and AVX2](#processors-and-avx2) |
| Many short searches in text on ARM64 | `replace` in SQL with 8 million hits: 0.39 instructions and 0.20 time on a Neoverse-V3 (0.24 cycles on a Neoverse-N2), but 1.00 and 0.98 on x86-64-v3 **[converted]** | Blood's compiler moves the result of a vector comparison to general registers and back one byte at a time (`umov`, `mov v.b[i], w`). `heme-simd` uses NEON instructions. See [hsqlite](tools/hsqlite.md#replace-on-long-text) |

### Blood tends to be ahead

| When | Example | Why |
|---|---|---|
| Very short runs | `htoml` doing nothing: 16.4 M against 14.9 M instructions. hjq: 17.7 M against 16.0 M **[converted]** | [Startup](#startup) |
| Tight loops over several slices with computed indices | hfzf scoring 1.13 before it was changed (now 1.06), hsd replacing one byte 1.12 to 1.16 before it was changed (now 1.01 to 1.02) **[converted]** | [Bounds checks](#2-each-vector-load-keeps-its-own-bounds-check) |
| Many tiny allocations | hjq with the system's allocator: 1.04 on average, 261 of 714 cases above 1.10 **[converted]** | Blood's allocator for small blocks |
| Code that edits a value in place while it lends out parts of it | `add` over strings in hjq 1.14 | The Rust version copies where the borrow checker or the converter cannot see that a move is enough |

### No difference once the algorithm is the same

Reading and writing files, walking directories, starting processes, hashing with the processor's instructions, SIMD searches.

## What the Rust side needed

The changes to loops, inlining, strings, lists and copies are in [the section above](#why-a-plain-translation-is-not-as-fast). As a list of what to reach for:

| Kind | Changes |
|---|---|
| Data structures | Text that keeps 23 bytes inside. Lists that grow by size classes. The layout of `std.Map`, not two tables at once |
| Memory | `heme-alloc`: copies above 2 MiB on macOS, `mallopt` on glibc **[main]**. A slab allocator for blocks of up to 64 bytes and free lists above that, only where it helps: `hjq` goes from 261 to 23 cases above 1.10 of 714; `htoml`, `hsed`, `hawk` and `hsort` gain nothing and keep the system's **[converted, not adopted yet]** |
| Loops | `copy_from_slice`, `copy_within`, `array_windows`, `reverse` in place of index loops. Slices cut to the limit before the loop. One window for all loads of a round |
| Functions | `#[inline(always)]` for what runs once for each candidate, `#[inline(never)]` for the arms of an interpreter |
| Threads | A pool that stays and sleeps at once when it has nothing to do |
| Build | `lto = "fat"`, one codegen unit, `panic = "abort"`, `overflow-checks = true` |

### Crates

| Crate | Verdict |
|---|---|
| `memchr` | Kept. As fast as Blood's searches and picks AVX2 at run time |
| `sha2`, `crc32fast` | Kept. `sha2` 0.10 was five times slower on ARM64, because it had no instructions for it there. Check the version |
| `compact_str` | Removed. The SQL engine used it for short text until Blood's own `str` was translated (`Str` of `heme-rt`, 23 bytes inside) |
| `rayon` | Removed from hsort. Idle threads yield 33 times before they sleep, which took up to 1.7 times the wall time on a busy machine at equal CPU time. A pool like Blood's gives 0.8 to 1.1 |
| `regex-automata` | Removed, although faster in places, because messages, limits and corner cases have to be Blood's |
| `mimalloc` | Tried for hmd and htoml: within 5 % either way, so not used |
| `std::collections::HashMap` | Fine for small maps. Replaced where memory or iteration order matters |

### Startup

A Rust program asks the system for more functions when it starts: 88 against 62 for htoml, 97 to 99 against 59 for hjq. On macOS each costs about 55,000 instructions, measured with programs in C. That explains nearly all of the gap of 1.4 to 1.9 million instructions. It is invisible in long runs and about 10 % of the shortest ones.

`panic = "abort"` does not help much: the standard library still brings the code that makes a backtrace. In an empty program it needs 24 of the 54 functions. Defining the ten `_Unwind_*` functions in the program itself, as functions that do nothing or stop, removes them:

| `--version`, macOS ARM64, smallest of 15 runs | Before | After | Blood |
|---|---|---|---|
| htoml | 17.33 M | 15.62 M | 15.81 M |
| hwc | 16.54 M | 14.78 M | 16.49 M |

- The price is the backtrace of Rust, which these programs never print. Exit codes and messages are the same in 14 ways to stop, among them a panic in a thread, an abort, a stack overflow and signals.
- It works only with `panic = "abort"`, and not in a program that contains C++ code with exceptions.
- On Linux ARM64 the gap is smaller: `hbat --version` runs 239,098 instructions outside the kernel, Blood 228,444. The stubs save about 36,000 in an empty program, and `libgcc_s` is not loaded any more. No tool was measured with them there.
- Of no use: other linker flags, an older deployment target, another panic hook.

**[converted, goes into the next version]**

### Processors and AVX2

AVX2 is a set of instructions of x86-64 processors that work on 32 bytes at once. The two languages choose differently whether a program may use it:

| | Default for x86-64 | Runs on | Vectors |
|---|---|---|---|
| Blood | `x86-64-v3` | Processors with AVX2. On others its programs do not start | 32 bytes, and `pshufb` to look 16 bytes up in a table |
| Rust | `x86-64` | Every x86-64 processor | 16 bytes (SSE2), and no lookup in a table |

So the same code, translated one to one, is much slower with `cargo install` and nothing else. `-C target-cpu=native` or `x86-64-v3` gives Rust what Blood has. ARM64 needs no flag, since NEON is part of every such processor.

Wall time divided by Blood's, on an AMD EPYC 7763 **[converted]**:

| Workload | Blood | Rust's default | `x86-64-v3` |
|---|---|---|---|
| `hwc`, words and longest line, mixed text | 20.2 ms | 5.40 | 1.21 |
| `hwc`, characters, mixed text | 4.8 ms | 5.10 | 1.95 |
| `hwc`, default counts, 90 MB of ASCII | 4.6 ms | 3.55 | 2.39 |
| `hwc`, lines, 90 MB of ASCII | 4.2 ms | 2.37 | 2.41 |
| `hhash`, BLAKE3 of 256 MB | 38.9 ms | 2.57 | 0.97 |
| `hloc`, two workloads | 55 to 61 ms | 1.23 and 1.25 | 1.04 and 1.05 |
| 16 others of `hdiff`, `hfzf`, `htoml` and `hhash` | | 0.75 to 1.06 | 0.71 to 1.02 |

Three causes are mixed in this table:

- **No lookup in a table.** `hwc` and `hloc` sort bytes into classes with one `pshufb`. With SSE2 alone, 16 comparisons stand for it. That is where the time goes in a profile. What the narrower vectors cost beside it was not measured.
- **A closure that was not inlined.** `heme-blake3` finds AVX2 at run time and needs no flag, but in the default build each vector instruction was a call of a function. That is corrected; the 2.57 is from before.
- **The processor.** What `x86-64-v3` leaves for `hwc` is a slow copy in the kernel, which of the processors measured only this one showed (see [Where large blocks start](tools/heme-alloc.md#where-large-blocks-start)). It costs 4 to 7 ms. On an EPYC 9V74 the same build takes 0.89 to 0.97 times as long as Blood.

A program could also choose at run time, as `memchr` and `heme-blake3` do. For `hwc` and `hloc` that means a second copy of the scanning functions and of the vector types, and a new reason for the `unsafe` in 23 places that rely on the build. We have not done it: the flag does the same, and the release workflow makes a build of each kind.

### Build settings

Compare only with `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, and overflow checks as in Blood. With other settings hjq seemed to have 40 cases above the limit; with these it has 23.

## Measuring

- **Repeat before believing.** Many "regressions" of 10 to 30 % were noise and vanished with 9 to 25 alternating runs. For directory walks even instructions vary by 30 %, because the kernel's work is counted.
- **Small counts need the smallest of several runs.** On a busy Mac about one measurement in 300 of a function of 2,000 instructions has 3,000 to 29,000 instructions of an interrupt in it. No other counter shows them. They only ever add.
- **Measure with a normal environment too.** The slow start of children was hidden for a long time because the test environment had almost no variables.
- **Keep `PATH` short when the start of a child is timed.** `posix_spawnp` tries every directory in turn. With 39 entries on a busy Mac, finding `true` took about 45 ms, against 8 ms with its full path. Blood calls the same function.
- **Make sure that the new program is measured.** A build that fails and leaves the old file in place gives convincing numbers.
- **A check that compared nothing reports no differences.** Print how many items were compared.
- **Do not compare an RSS upper bound as if it were a measurement.** On Linux, the child's `wait4` high-water mark can include the parent's pre-`exec` peak. Both benchmark tools try one untimed `ptrace` run when the value is indistinguishable from that floor; when tracing is unavailable, zero in JSON means unmeasured, with the bound separately recorded. Distinguish timed observations from the optional probe, whose prepare and cleanup hooks can still run even if the payload never starts. See [hbench](tools/hbench.md#verification).

- **More processor time is not always more work.** Two threads on one core slow each other down, so a program whose threads overlap better needs more processor time and less time. Pin both programs to one processor, then to two cores, before looking for a cause.
- **Compare the median of the processor time, not the least.** How threads meet on the cores differs from run to run, in both directions, so the least run is an accident and not the closest to the truth: for `hwc` on a Xeon 6973P-C it gave 1.11, the median of the same 30 runs 0.99.

## Open questions
- How much of hsed's 40 cases above 1.10 disappears with one bounds check for each round.
- Time on an idle machine with many cores. On shared machines with 3 or 4 cores, see the log of 2026-12-28.
- Whether the translated `hhash` is slow on an EPYC 7763 for the same reason as `hwc`: buffers that start where that processor copies slowly (log of 2026-12-28). It was not measured there.
- System calls on macOS, and page faults on both systems.

## Adding to this file

Add a finding when it says something about the languages, their libraries or the system that will help the next port. Results of a single tool belong in `docs/tools/<binary>.md`.

1. Correct or extend the section it belongs to. If it proves an earlier statement wrong, change that statement.
2. Add a line to the log below with the date, the evidence, and the state (**[main]** or **[converted]**).
3. Write *likely* when the cause was not tested.

### Log

| Date | Finding | Evidence |
|---|---|---|
| 2026-12-27 | First version, collected from the pages in `docs/tools/`, the history of the repository, and the notes of the conversion | `docs/tools/*.md` |
| 2026-12-27 | System calls are equal on one thread; Heme's hand-written pool makes fewer with several | `strace -f -c`, table above |
| 2026-12-27 | Page faults explain "too many steps" on macOS: the function runs 2,322 instructions, the counter says about 14,300 | Single steps in a Linux VM against the counter of macOS |
| 2026-12-27 | Safe Rust can be unsound without a compiler message: a lock guard that was `Sync` for every `T`, and system calls with addresses as plain public functions. Both came from hand-written parts, and a small crate without `unsafe` could misuse them | Review of all 247 `unsafe` blocks of the first converted version **[converted, being fixed]** |
| 2026-12-27 | Checking UTF-8 with `from_utf8` costs up to 2.06 times on text that is not ASCII | hjq, median of 7 runs |
| 2026-12-28 | Corrected: long lines were slow in hsd because of the work itself. On 60 MB `^` needed 1.11 times the instructions without the start, now 1.06 as a whole. The earlier entry (1.01 without the start) came from a smaller file: look for causes with the input that showed the problem | hsd, 21 runs each, macOS **[converted]** |
| 2026-12-27 | Removing unused functions by hand can change behavior without an error: a method of an `impl` goes, and the trait's default takes its place | Found by a test of the first converted version |
| 2026-12-26 to 27 | The ten reasons why a plain translation is slower | Reports of the conversion; the numbers are in the section |
| 2026-12-27 | Repeated UTF-8 checks and depth checks are the main cause of what is left in hjq (18 of 714 cases above 1.10, at most 1.30) **[converted]** | Profiles; the changes are not measured yet |
| 2026-12-27 | Blood's allocator for small blocks helps one tool of five | Sweeps of hjq and htoml, 6 to 9 inputs for the others |
| 2026-12-27 | Words that are not UTF-8 need another form in Rust | `hsed` and `hfd` against Blood, 46 commands, macOS **[converted]** |
| 2026-12-27 | A long `PATH` decides how long the start of a child takes | One test of `std/sys/process_tests.blood`: 20 of 20 runs pass with `PATH=/usr/bin:/bin`, 14 of 20 with 39 entries, at a load of about 300 |
| 2026-12-27 | A condition that proves an access does not remove its check; cutting the slice first does | hsd, one byte replaced by five: median of 9 runs, output to `/dev/null`, disassembly **[converted]** |
| 2026-12-27 | Text that is not ASCII is slow in a regex search because of one call for each character, not because of repeated UTF-8 checks | hsd, ten pairs of input and pattern, median of 5 runs, start-up taken off; disassembly **[converted]** |
| 2026-12-27 | Half of the functions that a small Rust program looks up at the start serve backtraces. Ten stubs remove them, and two tools start with fewer instructions than Blood | Counts of symbols and instructions, macOS and Linux ARM64; 681 conformance cases and 1,600 random cases of htoml and hwc without a difference **[converted]** |
| 2026-12-28 | Math functions are a trap without a compiler message. Blood computes `sin`, `exp`, `log` and `pow` itself; the translation called those of the system. The last digit differed, and the sign of `log(-1)` on x86-64. Thousands of random comparisons on macOS had missed it, because none aimed at math; the first run on Linux x86-64 found it. The first port does not have the mistake, since it uses `heme-math` | `hawk`: 40 of 40 runs differ with 17 digits on macOS; `hjq`: 30 of 32 **[converted, repaired]** |
| 2026-12-28 | Short single functions can be 1.5 to 4.5 times as slow while the whole query is faster than Blood. Measure the functions alone | SQL engine: integer parsing 1.58 to 2.37 alone, 0.82 in a query **[main, translated since: 0.90 to 0.98 alone]** |
| 2026-12-28 | A repair without effect may not be in the program at all | hjq, check of depth: 27 cases, 9 runs each, geometric mean 0.911 to 0.882 once it was really compiled **[converted]** |
| 2026-12-28 | Wiping memory with one `write_volatile` for each byte costs 20 times as much as filling the block and telling the compiler, with an empty `asm!` block, that it is read | `Bytes.zeroize` of 300 to 363 bytes: 3,884 against 193 instructions for one call, macOS ARM64 **[converted]** |
| 2026-12-28 | To write a short text into the free part of a `Vec` without `unsafe`, lengthen the list by a fixed number of zeroes, write there, and cut it. This is cheaper than an array on the stack that is then appended | `push_u64` 160 to 136 and `push_i64` 164 to 118 instructions for one call **[converted]** |
| 2026-12-28 | A plain translation is not slower everywhere. Of 15 patterns of calls to functions of `std.bytes.Bytes`, 10 took fewer or as many instructions as those written by hand for Rust, 5 took 1.3 to 6.6 times as many. Measure each function alone | 2 million calls each, least of 3 runs; same bytes **[converted]** |
| 2026-12-28 | The translated hash map needs 0.65 to 0.95 times the instructions of Blood's and as much memory (0.92 to 1.04) | Nine patterns of use, median of 5 runs, macOS ARM64; all 74 upstream tests on three systems **[converted]** |
| 2026-12-28 | A program that streams from a pipe may write more or less before it stops at broken input, from one run to the next, in Blood as in Rust. A comparison has to accept that one output begins with the other | bmd and hmd, the same document sent slowly: 5,046 bytes in 19 of 20 runs, none in one, both programs |
| 2026-12-28 | A function of the same name in Rust's library may do something else: `str::trim` also removes U+00A0 and U+3000, `{:?}` of a float takes the odd digit where two shortest numbers are equally near, `f64::max` does not say which zero it returns. The first port had two of these mistakes, too. Compare with inputs made for the difference, since random ones miss it | `datetime(1577836800, '<U+00A0>unixepoch')` in SQL: a date instead of NULL; 857 of 45,000 floats of `htoml` chosen near such ties **[main, repaired in htoml, hdu, hbench, hfd, hgrep and hsqlite]** |
| 2026-12-28 | Keep a sort of Rust's library only if every comparison passed to it is a total order. Rust's may stop the program where one contradicts itself, Blood's does not. They need 0.09 to 0.40 times the instructions of Blood's, but plain integers are mostly faster with Blood's radix sort | SQL engine: all comparisons read, the laws checked on every three of over 100 values, 340 sorts and indexes over NaN and other hard values equal to Blood **[main]** |
| 2026-12-28 | Two programs that measure in one directory give wild numbers and false differences | 18 of 261 cases of hsqlite "differed", Blood's own counts changed up to 100 times; none in a directory of its own |
| 2026-12-28 | Instructions counted on ARM64 say nothing about x86-64. On ARM64 no workload took over 1.10 times Blood's time on Linux, on x86-64 21 of 93 did although both programs were built for x86-64-v3. The default Rust build, without AVX2, is up to 7.3 times as slow as Blood (`hwc`, words of mixed text). Measure on every architecture | All 93 workloads, best of 30 runs in 3 rounds with the order reversed in one, on shared CI machines. Median of the tools for wall time: Linux ARM64 0.93, macOS 0.92, x86-64-v3 0.95, x86-64 by default 0.97 **[main]** |
| 2026-12-28 | Write down the processor with every time. CI gives a different one from run to run, and the same two programs compare differently on each | The first port against Blood, both for x86-64-v3: `hwc` and `hhash` up to 2.30 on an EPYC 7763 (Zen 3), 0.93 to 1.08 on an EPYC 9V45 (Zen 5). The cause is not known. The numbers for x86-64-v3 in the row above are from the EPYC 7763; the processor of the default build was not recorded, so the two builds must not be compared with each other **[main]** |
| 2026-12-28 | A test that compares processor time of two sizes also compares page faults. The larger input asked the system for 451 fresh pages on every run and the smaller one for none, so linear work looked 6 to 10 times as large for 4 times the input, and more so the faster the code was built. Keeping the memory between runs (`mallopt`) and taking the least of runs over 60 ms gives 2.9 to 4.1 | `pkg/md`, 19 inputs, 100 runs each on Linux x86-64 and ARM64 of GitHub: 416 of 3,800 ratios over 6 before, none after. The count of faults: Linux ARM64 VM |
| 2026-12-28 | Blood frees a value after its last use, Rust at the end of the block. A translation therefore needs more memory wherever a large buffer is dead before the next large one is made. It shows only from a certain size on, and only if peak memory is measured on each system | `hsd -p --json` kept its input beside the JSON made from the preview: 1.29 times the peak of Blood at 28 MiB of input, 1.35 at 56 MiB, 0.99 at 14 MiB. With `drop(input)` before the call 0.99 to 1.00. Linux x86-64, EPYC 9V45, glibc 2.43 **[main]** |
| 2026-12-28 | Where a buffer starts can decide the speed of a program, and Blood is lucky there and not careful. glibc starts a mapped block 16 bytes into a page, where an AMD EPYC 7763 (Zen 3) copies a file at 3 GB/s instead of 18. The threads of `bwc` get another place only because their first `malloc` is the large one; Rust's threads have asked for small blocks before | `pread` at all 256 places of a page on two EPYC 7763; `malloc`, `mallopt` and `pthread_create` of both programs traced on x86-64 and ARM64. `hwc` takes 1.2 to 2.4 times Blood's time there with 90 MB, and 0.89 to 0.97 times on an EPYC 9V74 **[converted]** |
| 2026-12-28 | On macOS every function of the system that a program names costs about 50,000 instructions at each start, also if it is never called. Look at `nm -u` before and after a new dependency | a C program with 20 such functions and one with 9 more: 12.2 and 12.7 million instructions; `hsqlite` with 8 more: 0.5 million, 3% of `--help` **[main]** |
| 2026-12-28 | A check that a port replaced with `true`, because its own stand-in never gave the other answer, came back as dozens of failing tests when the real stand-in was used. Keep the check of the source | SQL engine: `is_live()` of a shared mapping of a file in memory **[main]** |
| 2026-12-28 | What a short parallel step costs is Blood's design, not the translation. 5,000 short `par_map` take 147 million instructions on Heme's hand-written pool, 243 in Blood and 216 in Blood's runtime translated to Rust. On four tools the translated pool is 2 to 5 % slower than the hand-written one | `pbench`, least of 9 runs, Apple M1 Max; `hsort`, `hfd`, `hdu`, `hgrep` on two Linux systems, 20 rounds **[converted]** |
| 2026-12-28 | A pool with one queue under a lock is enough for jobs that are a share of a large work, but not for tiny ones. Scopes inside of jobs take 0.45 to 0.49 times as long on Blood's runtime, translated, with a deque for each thread | 100 times 16 scopes of 64 jobs, EPYC 9V74 and Neoverse-V3 **[converted]** |
| 2026-12-28 | Blood lets a thread sleep on one half of a 64-bit atomic. Rust and LLVM both forbid overlapping atomic accesses of two sizes unless all are reads, so a faithful translation has something undefined in it that works on today's machines. Heme's copy reads the whole word in the two places where this happened, and only the `futex` call still looks at one half | Miri; `std::sync::atomic`, "mixed-size accesses"; LLVM Language Reference **[converted]** |
| 2026-12-28 | The runtime of Blood does not say how its lists grow: the compiler writes the doubling of `reserve` in front of the call. A translation of the library alone was exact, and wrong. Compare the capacities of a running program, also for a list that already has a block | A program in Blood that makes room for 100 items at a time: 128, 256, 512, .. 32,768. The sizes that `bdu` and `hdu` ask `malloc` for, side by side **[converted]** |
| 2026-12-28 | Values that die late in Rust rarely cost memory. 393 lists of the translated tools grow or are read and stay alive while other calls follow, but of 313 commands with large inputs only `hdu -f` needed over 1.05 times the peak of Blood. A search of the source did not find its lists, because they come out of a pair; measuring did | 18 tools (all but `hsqlite` and `hpm`), files of 8 to 64 MB, macOS ARM64, medians of 3 runs; on Linux x86-64 and ARM64 none is above with both corrected. Two causes: `reserve` (see above) and the two lists of `hdu --flat`. `hsd -p --json` had been corrected before **[converted]** |
| 2026-12-28 | The copy loop of Blood's `slice.copy_bytes` is not worth its code outside of the SQL engine; `copy_from_slice` does as well | Instructions of all cases, before and after: `hcsv` (27 uses) 0.885 and 0.884 of Blood, `hsed` 0.891 and 0.891, `hgrep` 0.833 and 0.836 **[converted]** |
| 2026-12-28 | `a.append(&mut b)` of Rust copies into a new block of exactly the needed size when `a` is empty. `append_move` of Blood takes `b` as it is, with the room that is left in it. The copy is cheap; what is lost is the room: the next list that comes to it asks for a new block, and the next. A repair of the second step alone (twice the room) made another case worse, since macOS keeps a freed block of 20 MiB for later instead of giving it back. A log of the large blocks of both programs, one line for each with the footprint, showed in a minute what two rounds of reading had not | SQL engine, peak memory: 64 selects with `UNION ALL` 136 → 27 MiB (Blood 32), `UNION` of two large tables 122 → 94 (Blood 106), a list for `IN` 54 → 47 (Blood 46). 23 places **[main]** |
| 2026-12-28 | A choice between two values that depends on the data can be a branch in Rust and a conditional move in Blood. Neither instructions nor ARM64 showed it clearly; time and the disassembly on x86-64 did | `hsort --parallel=1 -n`, 2 million numbers of random sign, medians of 30 runs in turns, three rounds. Before: EPYC 9V45 1.08 to 1.09, Xeon 8573C 1.15, Xeon 8370C 1.08 to 1.09, Neoverse-V3 1.04. After: 1.00, 1.02, 1.01 to 1.02, 0.99 to 1.00. With positive numbers only there was no difference before **[main]** |
| 2026-12-28 | A check for overflow makes a count of bytes 1.4 to 11.7 times as slow, and only because the loop is not vectorized then. The library's `count()` has the check as well. In the tools nothing had to change for it: no hot loop is of this kind. Look at the whole call before you say that one side has no vectors: `scan_chars_only` of `hwc` seemed to have none, but one compiler had put the loop into its caller and the other had not | [Seventeen works in three ways](#the-same-work-in-blood-in-plain-rust-and-in-idiomatic-rust), `benchmarks/patterns/`, medians of 9 rounds on a Xeon 8573C and a Neoverse-N2. `hwc` on mixed text: 1.06 times the processor time of Blood on the Xeon, 0.93 on the Neoverse, 60 runs each; one range check a round instead of two, and another form of the masks, changed nothing **[main]** |
| 2026-12-28 | `hwc` takes more processor time than `bwc` with files of 90 MB on x86-64, and less time, because its threads run more at the same time and share the two cores of the machine | `-l`, medians of 60 runs, EPYC 9V45, processor time against Blood: 0.93 on one processor, 1.03 on two cores, 1.25 on the two threads of one core, 1.23 on all four, where the time is 0.85. The same on two Xeons; on Neoverse-V3, with one thread for each core, 0.97 to 0.99 **[main]** |
| 2026-12-28 | A ratio that looks too good deserves the same questions as one that looks bad. `replace` in SQL took 0.20 times the time of Blood on ARM64, and 0.98 on x86-64. Heme runs as many instructions on both; Blood runs 2.5 times as many on ARM64, because its compiler takes the masks of `find_pair_slice` apart byte by byte. The places that `perf` prints for a stripped program are offsets in the file, not the addresses of `objdump`: the first reading of the disassembly showed unrelated code | Same bytes for 1,000 rows and exit code 0. Instructions, Blood and Heme: 5,850 M and 2,309 M (Neoverse-N2, `perf stat`), 2,329 M and 2,340 M (x86-64-v3, callgrind). 44% of the samples of Blood on the Neoverse-N2 are `umov` and `mov v.b[i], w` **[converted]** |
| 2026-12-29 | As many instructions do not mean as much time. `Str`, written by hand after Blood's `str`, made a short text by writing it into memory in pieces of 8, 4 or 1 bytes. The move that followed read it in other pieces, and `==` read it with the 32-byte loads of `memcmp`. *Likely* the processor has to wait until such writes have left its buffer. Blood puts the three words together in registers (`str_small_words`) and compares short texts in overlapping words (`str_equal`); `Str` does both now. No fault of Rust, but easy to do there: a type that is filled byte by byte and then moved. Cache misses looked like the cause at first, 2 to 3 times as many as Blood's, but the function that has most of them takes about 1% of the time | `hjq` with `test` and `sub` on 300,000 lines, processor time against Blood, medians of 35 runs in turns, before and after: EPYC 9V45 1.13 and 1.00, EPYC 9V74 1.07 and 1.01, Neoverse-N2 1.02 and 0.95, Xeon 8370C 0.98 and 0.99. Instructions 1.00 on x86-64 before. The price: `repeated-join` of `hsqlite` 2 to 4% slower on x86-64, still 0.71 to 0.96 of Blood **[converted]** |
| 2026-12-31 | Linux peak RSS at or below the parent high-water mark is not an actual child measurement, for Blood or Rust. If tracing is refused, an extra prepared attempt may run cleanup without launching the payload; test that separately from a full invocation | Linux x86-64: a 4 MiB child measured 4,608 KiB post-exec but `wait4` returned 25,088 KiB with a 24 MiB parent. Tracing refused with EPERM; a 32 MiB payload measured 33,947,648 bytes in both `bbench` and `hbench`. Two incorrect test expectations fixed (91/93 → 93/93); no runtime difference **[main]** |
| 2027-01-02 | The checked program of Blood's compiler, translated to Rust as it is, makes the same system calls and allocations and needs 1.34 times the instructions. The main cause found is control flow written as a state machine | Interposed counters, `proc_pid_rusage`, a sampling thread, medians of 21 runs; section above |
| 2027-01-02 | Structured control flow for every function took the same program from 1.29 to 1.09 times Blood's instructions | Three builds in 12 alternating runs; section above |
