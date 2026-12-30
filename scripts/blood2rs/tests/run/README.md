# Run tests of the rules

    python3 run.py            # everything; about 30 s once Blood's answers are kept, some minutes the first time
    python3 run.py defers     # translates and builds everything, compares one case
    ./check.sh                # only asks Blood whether it accepts the cases
    python3 test_prop.py      # runs prop/ as Blood tests and as generated Rust #[test] functions

    python3 run.py --save     # also writes the Rust and Blood's answers to `golden/`
    python3 run.py --golden   # compares the Rust in `golden/` with those answers, without Blood and without its sources

Each case is `src/NAME.blood` with `pub fn case_NAME(mut r: Rec)`. All cases are one Blood program and one Rust
crate. A case writes numbered results: `if r.on() { r.u(f(x)) }`, with one `put` for each `on`.

- **A stop is a result.** Overflow, a bad index or a failed contract ends the Blood program, and `run.py` starts
  the case again behind it. The kinds of stops are compared (`KIND` in `run.py`), not their texts.
- **`DIFFERS`** is a rule that is wrong without a word. **`STOPS`** is code without a rule, or Rust that does not
  compile. `run.py` cuts such a result or function out of the crate and goes on, so the rest is still compared.
- `src/int_*` and `src/conv_*` come from `mkint.py`, `src/main.blood` from `run.py`. `src/rec.blood` is written by
  hand in Rust (`rust/rec.rs`), so that the report does not depend on the rules it tests.
- The crate is built with overflow checks and without debug assertions, so a `debug_assert!` counts as missing.
- `out/` holds copies of the converter and of the last `heme-rt` that built, so edits during a run do no harm.
- `out/blood/` keeps Blood's answers by the content of the case. Delete it after a change of `rec.blood` or of the
  toolchain.
- `golden/known.json` lists the saved results that are not equal: those that differ, with what Rust answers, and those of
  functions that `heme-rt` does not have yet. A result that is not as listed fails, also when it has become equal.
  `run.py --golden --accept` writes the list anew; read its diff. Save again after every change of a rule or a case.

Functions of all cases share one namespace: their names must differ. The sign and payload of a new NaN are not
compared. Cases named `std_*` compare std functions; the rest compares the language. `@target` is not covered: Blood's checker takes one definition of a name outside of `extern` items.
