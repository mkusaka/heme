# heme-simd

Vectors of bytes and small integers as a library: a Rust port of the part of Blood's `std/simd.blood` that the ported tools and the SQL engine use.

## Usage

```toml
heme-simd = { path = "../heme-simd", version = "0.1.0" }
```

```rust
use heme_simd::U8x64;

/// Bit `i` says whether byte `i` ends a line.
fn newlines(block: &[u8; 64]) -> u64 {
    U8x64::from_array(*block).eq(b'\n').bitmask()
}
```

| Item | Purpose |
|---|---|
| `U8x16`, `U8x32`, `U8x64`, `I8x*` | Bytes |
| `I16x8`, `I16x16`, `I16x32`, `U32x4`, `U32x8`, `U32x16`, `I32x*`, `U16x*` | Wider lanes. `I32` has only `+` and `reduce_add` for the results of `I16::madd`. `U16` has `+`, `*`, `>>` by one amount for all lanes, and the bits of `U8` and `U32` |
| `M8x*`, `M16x*`, `M32x*` | What a comparison returns: every lane is all ones or all zeros |
| `U8<R>` and the others with `R: Raw` | The same types for code that is generic over the width |
| `HAS_SWIZZLE` | Whether the build has a table lookup. Without one, compare with every member of a set instead |
| `ONE_REGISTER_OF_32` | Whether 32 bytes fit into one register |

- `load` and `store` panic at an access out of bounds. A window of fixed size (`windows(67)`, `as_chunks`) lets the compiler drop the check from a loop.
- Test with `any` in the loop and call `bitmask` only for a hit. On ARM64 a bit mask costs several instructions.
- `mask.to_u8()` is 255 where the mask is set, so subtracting it counts hits per lane.
- `low_nibbles` and `high_nibbles` look up half a byte and are cheaper on x86-64 than `swizzle`, which must also give 0 for an index above 15.

## Targets

The instructions are chosen when the crate is compiled, as in Blood. Nothing is detected at run time.

| Build | 16 bytes | 32 bytes | 64 bytes | Table lookup |
|---|---|---|---|---|
| ARM64 | NEON | 2 registers | 4 registers | `tbl` |
| x86-64 with `-C target-cpu=x86-64-v3` or `native` | SSE | 1 AVX2 register | 2 AVX2 registers | `pshufb` |
| x86-64 by default | SSE2 | 2 registers | 4 registers | none; `swizzle` tries all 16 entries |
| Others | arrays | arrays | arrays | arrays |

Blood builds for x86-64-v3 and its programs do not start on older processors. The default Rust build starts there but is slower than Blood on newer ones.

## Port map

| Blood | Rust | Kind | Notes |
|---|---|---|---|
| `std.simd.u8x16`, `u8x32`, `u8x64` | `lib.rs`: `U8` | same | |
| `std.simd.i8x*`, `i16x*`, `u16x*`, `i32x*`, `u32x*` | `lib.rs`: `I8`, `I16`, `U16`, `I32`, `U32` | partial | Only what the tools and the SQL engine use. `U32` has `+`, `-`, `*` and `reduce_add`, which wrap, `<<` and `>>` by one amount for all lanes, and `rotate_left`. `U16` has `<<` and `>>` of the same kind. A comparison of 32-bit lanes has a `bitmask` with one bit for each lane. `M8x16::widen` turns a comparison of bytes into one of 16-bit lanes, since a mask in Blood has only a number of lanes and selects lanes of any width. `load_slice` is `load`, and `load` from bytes is `load_bytes`. `i16x16.widen_u8` is `I16x16::widen` |
| `std.simd.boolx16`, `boolx32`, `boolx64` | `lib.rs`: `M8`, `M16`, `M32` | same | A type for each lane size. On x86-64 a bit mask passes an empty `asm!`, as in Blood: LLVM otherwise takes it apart into single bits |
| `alignr`, `load_tail`, `compress` | the same names | same | `compress` is there for 16 bytes, and as `compress8` for 8 |
| Code generation of `simd<T, N>` | `raw.rs`, `neon.rs`, `x86.rs`, `scalar.rs` | replaced | `core::arch`. LLVM splits a wide vector for Blood; here `Two` does it |

Not ported because no tool needs them: floating-point vectors, conversions, dot products, `u16x16`, saturating `i8` and `i16`, `rotate`, `clamp`, and `boolx2` to `boolx8`.

Additions: `in_range`, `has`, `high`, `first`, `count`, `to_u8`, `and_not`, `low_nibbles`, `high_nibbles`, `after1`, `after2`, `join` and `low`. Blood's tools spell these out.

## Test map

`tests/registers.rs` compares every operation of the registers with plain loops for 16, 32 and 64 bytes. Run the tests in both x86-64 builds, because each only covers its own code:

```sh
cargo nextest run -p heme-simd
RUSTFLAGS="-C target-cpu=x86-64-v3" cargo nextest run -p heme-simd
```

`avx2_is_used_if_the_build_has_it` fails if the second build falls back to SSE2.

Of the 22 tests in `std/simd_tests.blood`, 10 are in `tests/std_simd.rs` under their own names, without the types that are not ported:

| Blood | Ported |
|---|---|
| byte SIMD ops, masks, prefix_xor, … match scalar loops | yes |
| i8x16/32/64, u16x16, i16x8/16, … match scalar lane references | yes |
| unaligned byte and typed-slice SIMD loads and stores … | yes |
| u8x16, u8x32, u8x64, and u16x16 companions … | yes |
| load_tail pads every tail length … | yes |
| boolx2, boolx4, … masks match exhaustive small masks and wide edges | yes |
| u8x16, u8x32, and u8x64 usdot and compress … | `compress` only |
| integer and mask SIMD loads, stores, and lanes trap bounds_check … | yes |
| dot-product, madd, and compress …; sdot, udot, madd, and widening … | `madd` of the first only: no dot products. `compress` is covered above |
| u32x4/8, i8x16/32/64, … companions cover min, max, sat, wrap, popcount, rotate, and clamp edges | the sums, differences and splats of `u32`. The others are not ported, or are in `registers.rs` |
| Seven tests of floating-point vectors and conversions | no: no such vectors |
| typed-slice and byte load/store round-trips … and fused DSP loops | no: floating-point loops |
| clamp traps requires_violation … | no: no `clamp` |
| compile-time VM SIMD differential digests … | no: tests Blood's compile-time interpreter |
| std.bytes mask64 variants, find_byte3, … | no: tests `std.bytes`. The tools that need its searches port them |
