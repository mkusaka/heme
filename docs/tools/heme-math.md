# heme-math

Floating-point math that gives the bits of Blood's `std/math` on every platform. `hjq`, `hawk`, `hbench`,
`heme-sqlite-engine` and `heme-terminal` use it. The functions of Rust's `f64` call the system's libm, whose last digit
differs between systems and from Blood's.

The code is `+ - * /`, `sqrt` and bit operations. Rust never fuses a multiplication and an addition by itself, so the
result does not depend on the processor. The order of the operations matters; do not simplify expressions.

## Port map

| Blood | Heme | Status |
|---|---|---|
| `std/math/exp.blood` | `src/exp.rs`, `src/single.rs` | same |
| `std/math/trig.blood` | `src/trig.rs`, `src/single.rs` | same |
| `std/math/atan.blood` | `src/atan.rs`, `src/single.rs` | same |
| `std/math/special.blood` | `src/special.rs`, `src/single.rs` | same |
| `std/math.blood`: error-free sums and splits | `src/lib.rs`, `src/single.rs` | same |
| `std/math.blood`: `min`, `max`, `minimum`, `maximum`, `clamp`, `fma`, `lerp`, `smoothstep`, `signum`, `rem_euclid`, `copysign`, classification | none | Not ported. No tool needs `lerp`, `smoothstep`, `minimum` or `maximum`, and `std` has the others. |
| `std/math/round.blood` | none | Not ported. IEEE 754 defines these exactly, and `std` has them. |
| `std/math/float_scratch.blood` | none | Not ported. It is scratch space for decimal formatting. |
| `apps/bjq`: elementary and special functions, `libm_cbrt` | `src/jq.rs` | same |

`jq::libm_cbrt` and `jq::sp_exp` are what `bjq` prints. They are not the `cbrt` and `exp` at the root.

## Test map

| Blood | Tests | Ported | Heme |
|---|---|---|---|
| `std/math_tests.blood` | 33 | 21 | `tests/std_math.rs` |
| `std/math/special_tests.blood` | 4 | 4 | `tests/std_math.rs` |
| `compiler/std_tests/math_tests.blood` | 17 | 15 | `tests/std_tests_math.rs` |
| `std/math/float_scratch_tests.blood` | 4 | 0 | |

- Not ported: the tests of functions that are not ported (12, 2 and 4). `compiler/std_tests/math_round_tests.blood` tests rounding and integers and is not counted.
- For the same reason, 8 of 48 and 6 of 34 rows are left out of the tables of constants.
- Blood compares compile-time results with run-time ones. Both sides run at run time here.
- Blood's allocation budgets are not checked. Nothing in the crate can allocate.
- A property test runs with 32 fixed seeds. Blood draws one seed per run.

`tests/fixed_values.rs` keeps the results the same on other systems. It has 34 functions with six values each that
`bjq` printed, and checksums over 4,096 arguments each for 34 functions, among them `exp` and `cbrt`.

## Verification

Compared with Blood's binaries on macOS (arm64), without a difference in the last digit: 288,060 values of `bsqlite`,
330,020 of `bawk`, 141,020 of `bjq`, and 300 numbers of `bbench --compare`. No Blood command prints the `cbrt` at the
root, so only the ported tests cover it.
