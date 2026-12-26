# heme-blake3

BLAKE3 as a library: a Rust port of the plain hash in Blood's `std/hash.blood`. `hhash` uses it.

## Usage

```toml
heme-blake3 = { path = "../heme-blake3", version = "0.1.0" }
```

| Item | Purpose |
|---|---|
| `hash(&[u8]) -> [u8; 32]` | An input in memory |
| `Hasher::new`, `update`, `finish -> [u8; 32]` | An input in pieces of any size. `finish` does not end the hash |
| `subtree_cv(data, first_chunk) -> Cv` | A complete subtree: a power of two of 1,024-byte chunks, at an offset that is a multiple of its size |
| `chunk_cv(data, chunk) -> Cv` | One chunk of up to 1,024 bytes that is not the whole input |
| `parent_cv(left, right) -> Cv` | Joins two subtrees |
| `parent_root(left, right) -> [u8; 32]` | Joins the two halves of the whole input |

Pieces of 256 KiB or more keep `Hasher` in its fastest path. Hashing is on the calling thread; `crates/heme-hash/src/digest.rs` shows how to spread it over threads.

A caller of the `blake3` crate replaces `finalize()` with `finish()`, which returns the bytes instead of a `blake3::Hash`.

## Port map

| Blood (`std/hash.blood`) | Heme | State | Reason |
|---|---|---|---|
| `compress_8chunks_x8_blocks`, `compress_16chunks_into`, `mix_block_x8`, `transpose_u32x8` | `chunks`, `chunks8`, `chunks16`, `mix`, `lanes.rs` | same | Eight lanes are two NEON or SSE2 registers, or one AVX2 register when the processor has it |
| `compress_4chunks_x4_blocks`, `mix_block_x4` | `chunks4`, `mix` | same | |
| `merge_gstack_top`, `merge_gstack_half`, `collapse16/8/4_to_output` | `Groups`, `parents8`, `halves16/8/4` | same | |
| `mix_rows_x4`, `compress_cv`, `compress_chunk`, `compress_partial_chunk` | `compress`, `chunk` | same | |
| `Blake3.update`, `update_aligned_pow2`, `flush_gstack`, `push_cv`, `finish` | `Hasher` | same | |
| `blake3`, `hash_multi_chunk` | `hash` | same | An input that is not a whole number of batches goes through `Hasher` for all of it, not only for its tail |
| `blake3_subtree_cv`, `blake3_chunk_cv`, `blake3_parent_cv`, `blake3_parent_root` | the same names without `blake3_` | same | |
| `update_aligned_pow2_x4`, `mix_rows_scalar` and the other wasm32 paths | none | missing | Heme has no wasm32 target |
| Keyed hashing, key derivation, longer output, wiping of keys | none | missing | No ported tool uses them |

## Verification

The tests compare every batch boundary, inputs past 4 MiB, sixteen ways to split an input, subtrees of up to 8 MiB, and chunk numbers around 2^32 with the `blake3` crate, which is a dependency of the tests only.
