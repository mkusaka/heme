# blood2rs

Translates Blood sources to Rust, one item to one item, with the comments. What has no rule stops with a message; nothing is skipped silently.

## Use

`paths.py` names the places: `BLOOD_DIR` (the pinned sources in `pinned` or `src`, the compiler in `toolchain`), `B2R_WORK`, `B2R_CACHE`, and `B2R_EXPANDED`, where `derive.py` keeps what the
derives of the sources stand for.

```sh
python3 gen.py hsed ../../crates/heme-sed/src          # one tool or package; prints what has no rule
python3 rt.py make                                     # heme-rt/src/made: the functions of std that all tools use, and their tests
```

- A tool needs a line in `TOOLS` of `gen.py`: its name, the directory of its sources, their namespace, and the packages it uses with their Rust crates.
- `gen.py` writes everything in `src` but `root.rs`, `lib.rs`, `bin.rs` and `raw.rs`. Never edit its output: a wrong line is a missing or wrong rule (but see below for "Hand edits"). It also writes `used.txt`, what the tool uses of std.
- `names/` has these lists for all tools, and those of heme-rt itself (`rt-*.txt`). One `heme-rt` serves them all. With the tests of std, `ONLY=only.txt` keeps parts out that only a test would need, and
  `std-tests.tsv` has the reason for each test that is left out. `std_tests.py` checks that list, `replaced.py` that of the functions that are not translated.
- The messages of `gen.py` must be empty before compiling makes sense.
- Some tools have lines that are changed after the translation, above all where Blood reads one field through a view while a method changes another. The page of the tool lists them under "Hand edits". Make them again
  after translating.
- The tests of the sources (`*_tests.blood`) become `src/tests/*.rs` and run with `cargo nextest run`.
- The binary comes from `heme_rt::main!`, which keeps the arguments as bytes and occupies closed standard outputs.
- Try tools that write to their input files only in a throwaway directory, with the binary set to `chmod a-w`.

Whatever a translation uses besides Blood and the translator is named on standard error (`paths.part`). A file from outside of the repository stops it: nobody could make the same again. `B2R_OUTSIDE=1`
allows it, for trying something out.

`B2R_JOBS` sets the number of workers (2). The syntax trees are kept in `B2R_CACHE` under the contents of parser and source, so all copies share them.

## Files

- `bparse.py`: the parser. `b2r.py`: names and types (`World`), and the writer (`Emit`). `b2r_std.py`: rules for functions of std that Rust has.
- `gen.py`: one program or package. `genrt.py`: the functions of std that programs use, to `heme-rt/src/made`. `gentest.py`: tests of std.
- `stage.py`: puts sources in another order before `gen.py` reads them, for `git`, `gitindex`, `hfd`, `hgrep` and the three codecs of `std.compress`. It changes names of packages and nothing else.
- `rt.py`: runs `genrt.py` with everything that it takes, all of it here: the lists in `names/` and `rt/`, and `rt/sources.patch`. `rt.py check` compares the result with the crate.
- `fixes.py`: replacements in the text of `heme-rt/src/made`, each with its count. A last resort; it does not touch programs.
- `tests/run`: small Blood functions, run by Blood and as translated Rust, and compared. Every new rule gets a case here, whose functions and types have a prefix of their own. `check.sh` asks Blood whether it takes them.
- `rustfns.tsv` and `rustfns.py`: functions of Rust under a name that Blood has too, and which of them the converter may write.
- `tests/ir`: compares calls, overflow, widths, and signs with the output of Blood's compiler.

## What to know about the output

- `u64` stays `u64`; an index gets `as usize`. `Bytes` is `Vec<u8>`, and `Str` is one alias in `heme-rt`.
- Overflow stops the program (`overflow-checks = true`), except in functions with `@overflow(wrap)`, which use `wrapping_*`.
- A function that fails in several ways returns `rt::OneOfN<..>`, its members sorted by name. Conversions are written out.
- `priv` becomes `pub(crate)`.
- Names that the converter makes up end in `__`, so that they cannot hide a name of the program.
- The parts of a list, call, or literal are worked out from left to right. Where one has to come early for the borrow checker, everything in front of it that may do or stop something comes along.

## `unsafe` and what is public

- What Blood marks `priv` in `std` is `pub(crate)` in `heme-rt` (`vis.py`). `raw`, `ffi` and `term_exit` are private: they take addresses as numbers.
  A function of them that a program needs is made public by itself. If it asks something of its caller that the types do not say, it is a
  `pub unsafe fn` with a `# Safety` section. `reach.py` lists every safe public function through which a number becomes an address.
- `rt::held` is written only where a plain borrow does not compile. A translated program has no other `unsafe`.
- The lints `unconditional_recursion`, `unreachable_code`, `unused_must_use`, `overflowing_literals` and `arithmetic_overflow` are forbidden in what
  is written, and `lints.py` looks for them with every `allow` taken out. `unused_assignments` is allowed, because Blood wants a first value for
  every variable; compare a new one with the source.

## Hand edits

`edits/` has every line of a translated crate that is not the output of `gen.py`, as one patch for each package. After a change of a rule or of Blood:

```sh
python3 gen.py hfd OUT && python3 edits.py apply hfd OUT   # stops where a patch does not fit; look at that place
python3 edits.py make hfd                                  # writes edits/hfd.patch again from what the crate has
python3 edits.py check                                     # translates everything, applies, compares with the crates: 0 lines may differ
```

`root.rs`, `lib.rs` of a program, `bin.rs`, `raw.rs`, `mod.rs` and what else `check` names at its end are written by hand as whole files and are not in the patches.
`edits/heme-rt.patch` is the same for `heme-rt/src/made`; `rt.py patch` writes it. The rest of `heme-rt/src` is written by hand.
Lines changed (removed and added), and why. The page of each tool in `docs/tools` has the places.

| Package | Code | Tests | Reason |
| --- | ---: | ---: | --- |
| `cli` | 15 | 0 | `Bytes` and `Vec<u8>` are one type in Rust, so one of them reads its option through a type of its own |
| `hbat` | 24 | 56 | `unsafe` with its reason around calls that take a handler or fork; a child that is taken out of its place |
| `hgrep` | 79 | 18 | `unsafe` with its reason around the calls that start a decoder; buffers that leave their owner while they are read, as in `hfd`; the names of its variables |
| `hfd` | 143 | 38 | A buffer of the walk is read while a method changes the rest: it is taken out and put back. The name of the language in the help. Tests: names of files of this repository, a message on failure, `git` without the settings of the user |
| `hdu` | 42 | 2 | As in `hfd`, for two functions; the order of two `&mut` in one call; two lists given back after their last use; the name of the language |
| `gzip` | 76 | 0 | As in `hfd`; the main loop of the decoder checks its bounds once for each round |
| `zstd` | 85 | 0 | As in `hfd`; copies inside of one buffer, and the main loop, check their bounds once |
| `deflate` | 2 | 18 | A borrow spelled out |
| `fuzzy` | 34 | 0 | The two rows of the matrix are picked once for each row, so that Rust sees that they are different and drops checks of bounds |
| `hsd` | 43 | 6 | Bounds checked once in two loops; two large buffers freed after their last use, as Blood does; an early return inside of an expression; `ref` in patterns of tests |
| `hjq` | 62 | 112 | A value that is given away in a deferred block; one loop in a function of its own, which saves a call for each leaf; the name of the language. Tests: a stack of 256 MiB, as Blood's main thread has |
| `hbench` | 68 | 0 | `unsafe` with its reason around the calls that prepare a child; paths of functions of `raw.rs` |
| `walk` | 9 | 6 | `mut` that is not needed; a borrow that needs no `held` |
| `gitindex` | 0 | 54 | `git` without the settings of the user, who may sign commits; a borrow of a value that ends too early; text compared with text |
| `terminal` | 3 | 17 | `unsafe` around `fork`; one test reads the intermediate code of Blood's compiler and is ignored; a text that is given away twice |
| `hloc` | 2 | 2 | The name of the language in the help |
| `hsort` | 78 | 85 | `sysctl`, which `bsort` declares as an `extern service`, for the size of the memory; the sign of a number without a branch, at eight places. Tests: the layer that counts how often it is asked for the width of the pool, for which the trait of `heme-rt` has fewer functions; a view that becomes an owned text |
| `hsed` | 0 | 4 | A counter behind a lock is read, not borrowed |
| `hpm` | 2 | 0 | A comparison through a reference |
| `tui` | 0 | 2 | Rust ends with another signal when memory runs out |
| `heme-rt` | 0 | 66 | Types that stand only in Blood's source; owned texts and views of them; bytes behind the length of a list, which Rust has no safe way to read |

The other 21 packages have none. Rules could take over: borrows, `mut` and `ref` that are spelled wrong (`walk`, `hpm`, `deflate`, `gitindex`, the tests of `hsd`),
the early return in `hsd`, the order of two `&mut` in `hdu`, the values given away in deferred blocks in `hjq`, and the paths in `hbench`. No rule will know when a whole function may take a buffer out of its owner, how a
loop has to look for the compiler to drop checks, why an `unsafe` call is right, or what differs between the two languages and test environments.
