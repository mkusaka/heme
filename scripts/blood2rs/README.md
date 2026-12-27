# blood2rs

Translates Blood sources to Rust, one item to one item, with the comments. What has no rule stops with a message; nothing is skipped silently.

## Use

`paths.py` names the places: `BLOOD_DIR` (the pinned sources in `pinned` or `src`, the compiler in `toolchain`), `B2R_WORK`, `B2R_CACHE`, and `B2R_EXPANDED`, where `derive.py` keeps what the
derives of the sources stand for.

```sh
python3 gen.py hsed ../../crates/heme-sed/src          # one tool or package; prints what has no rule
python3 genrt.py ../../crates/heme-rt names/*.txt      # the functions of std that all tools use
```

- A tool needs a line in `TOOLS` of `gen.py`: its name, the directory of its sources, their namespace, and the packages it uses with their Rust crates.
- `gen.py` writes everything in `src` but `root.rs`, `lib.rs`, `bin.rs` and `raw.rs`. Never edit its output: a wrong line is a missing or wrong rule. It also writes `used.txt`, what the tool uses of std.
- `names/` has these lists for all tools, and those of heme-rt itself (`rt-*.txt`). One `heme-rt` serves them all. With the tests of std, `ONLY=only.txt` keeps parts out that only a test would need, and
  `std-tests.tsv` has the reason for each test that is left out. `std_tests.py` checks that list, `replaced.py` that of the functions that are not translated.
- The messages of `gen.py` must be empty before compiling makes sense.
- The tests of the sources (`*_tests.blood`) become `src/tests/*.rs` and run with `cargo nextest run`.
- The binary comes from `heme_rt::main!`, which keeps the arguments as bytes and occupies closed standard outputs.
- Try tools that write to their input files only in a throwaway directory, with the binary set to `chmod a-w`.

`B2R_JOBS` sets the number of workers (2). The syntax trees are kept in `B2R_CACHE` under the contents of parser and source, so all copies share them.

## Files

- `bparse.py`: the parser. `b2r.py`: names and types (`World`), and the writer (`Emit`). `b2r_std.py`: rules for functions of std that Rust has.
- `gen.py`: one program or package. `genrt.py`: the functions of std that programs use, to `heme-rt/src/made`. `gentest.py`: tests of std.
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
