# Do the translated functions still say what Blood's say?

Compares every function of a package in two compilers' own words: Blood's LLVM IR and the MIR of rustc. It needs no
input data and no tests of the translation, and it finds errors that compile and pass tests.

    sh capture.sh regex pkg/regex               # Blood's IR, with everything the package's tests reach -> cap/regex (once)
    sh mir.sh CRATE_DIR heme-regex out.mir      # the translation: a library crate that compiles
    python3 check.py regex cap/regex out.mir CRATE_DIR [pkg/regex ..] [-k.]     # -k: list the functions that match
                                                # -wregex: also compare the calls of another translated package
    sh both.sh pat_atom 60 SOURCES/pkg/regex CRATE_DIR/src    # both sources of a function
    python3 mutate.py                           # plants 9 errors in a copy of fresh/ and expects all to be found

`CRATE_DIR` in the last argument of `check.py` is the directory that paths in the MIR start from: the root of the
workspace for a crate in one. A program can be checked as well if its functions are built as a library.
`cap/NAME.pkl` keeps what was read, so the IR (2.6 GB for bsqlite) can be deleted.

| Kind | Meaning | Must be empty |
| --- | --- | --- |
| CALLS | which functions of the package are called, and how often. Equal names in different modules are told apart | yes |
| EXTRA | calls of a function that Blood's package does not have, except in `rt::` | yes |
| MODE | how many additions, subtractions and multiplications of a width wrap, against those that stop; and more `checked_`, `saturating_`, `overflowing_` than the source has | yes |
| WIDTH | an operation, comparison or conversion with a width or sign that Blood's function does not have | yes |
| LIMIT | `<=` or `>=` where Blood has `<` or `>`, or the reverse | yes |
| CONST | a number that Blood's function does not have (named constants of the crate are looked up) | yes |
| ARGS | a call that gets a number or a parameter of the function where Blood gives another one | yes |
| COUNT | another number of them. Blood puts small functions of std in place, folds constants, and so on | no |

A known difference goes into `allow/NAME.txt` with its reason. An entry that no longer applies is an error too.

## Conditions

    python3 conds.py regex CRATE/src pkg/regex [-k]

compares the two sources, not the compilers: how many `if`, `while`, `&&`, `||`, `else`, `continue`, `for`, `loop` and
`assert` a function has. The translation keeps every one, so another number is an error, as is one `!`, `return`, `break`
or `match` less. No IR is needed, so it covers functions that no test reaches. The kind in `allow/NAME.txt` is `COND`.
regex (954 functions) and hsed (338) have no difference. It found the 5 functions of hsed in which a rule for branches of
other systems had dropped conditions; the checks on the IR do not count branches.

## What the IR of Blood has

- Names with package and namespace, one instance per type. No line numbers. Names are cut at 64 characters.
- Calls before LLVM inlines anything. Blood's own compiler has put in place: small functions of std, functions of the
  package that take a closure (`find_name`), and branches for other systems. A deferred call is repeated at every exit.
- `uadd.with.overflow` where it stops, plain `add` where it wraps. `add nuw` where it proved that nothing overflows; in a
  function with `@overflow(wrap)` that counts as wrapping, elsewhere as stopping.
- `blood build --emit=ir` has the functions a program reaches. `capture.sh` takes the tests instead, which reach nearly
  all of a package. They run on a backend of Blood's own by default; `BLOOD_DEV_BACKEND=llvm BLOOD_DEV_CC=clang` sends
  them through clang, and a wrapper in `bin/` copies what it gets.

## What it does not see

The order of operations, arguments that are neither a number nor a parameter handed through, calls where one side has more
arguments (a slice is two in the IR; `check.py` says how many), a number of Blood that is missing here, the text of messages, calls of std and `heme-rt`, floating point, SIMD, functions that no test of Blood reaches, and code for Linux
when it runs on macOS.

## Results so far

| Translation | Functions compared | Differences that must not be | Without any difference |
| --- | --- | --- | --- |
| pkg/regex by blood2rs (`fresh/`) | 945 of 954 | 0 | 915 |
| crates/heme-sqlite-engine | 4,344 of 4,768 (172 left out on purpose, 223 without IR) | 0 after 17 explained functions | 3,897 |
| crates/heme-regex in the repository (old translator) | 945 | 157 with MODE, 9 WIDTH, 2 LIMIT | 721 |

The other functions differ in COUNT only.

Everything large (`cap/`, builds, MIR) is in `convert/ir-work/`; `cap` is a link to it.
