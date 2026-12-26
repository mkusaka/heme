# heme-alloc

The system's memory allocator as a library, with the rules that Blood's runtime (`std/rt/buf.blood`) has for large blocks.

## Usage

```toml
heme-alloc = { path = "../heme-alloc", version = "0.1.0" }
```

One line in the program, not in a library:

```rust
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;
```

| System | Rule | Why |
|---|---|---|
| macOS | A block that is larger than 2 MiB before and after a change of size is copied to a new one | The system resizes such a block in place. Once it is freed, a block of another size does not use its pages again, and memory grows |
| Linux with glibc | The first block of 128 KiB or more calls `mallopt`: blocks of up to 32 MiB stay on the heap (`M_MMAP_THRESHOLD`), and up to 64 MiB of free heap is kept (`M_TRIM_THRESHOLD`) | A growing vector stays in place and its pages are used again, without new page faults |
| Others, musl included | None | |

Everything else goes to the system unchanged.

- **It is worth it for programs that build several large vectors.** While a block is copied, both exist, so a program that builds a single vector has a higher peak: a vector that doubles needs one and a half times its new size for a moment.
- `mallopt` is not called if another thread runs, if glibc cannot tell (before 2.32), or if the user set `MALLOC_MMAP_THRESHOLD_`, `MALLOC_TRIM_THRESHOLD_` or `GLIBC_TUNABLES`. A program that starts its threads first is therefore not tuned.
  The programs that use the crate are: `htoml` has no other threads, `hsqlite` starts one only for very deep expressions, and `hgrep` makes a block of 128 KiB before its first worker in every mode that was looked at (search, count, sorted, a list of patterns, `--files`).
- Musl is left out when the crate is compiled, so nothing there refers to `mallopt`.

## Effect

The SQL engine on macOS 27 (ARM64), one statement repeated 64 times, peak memory footprint:

| Statement | Blood | Rust's default | heme-alloc |
|---|---|---|---|
| `IN (SELECT ...)` | 39 MB | 483 MB | 57 MB |
| Join | 31 MB | 456 MB | 26 MB |
| `ORDER BY` | 28 MB | 285 MB | 25 MB |
| Window function | 42 MB | 310 MB | 57 MB |

Over 40 statements that run once, CPU time went from 0.87 to 0.88 of Blood's and peak memory from 0.76 to 0.84 (geometric means). The largest ratio of memory was 1.27.

The effect on Linux has not been measured.

## Port map

| Blood (`std/rt`) | Rust | State | Notes |
|---|---|---|---|
| `buf.blood`: `DARWIN_REALLOC_MAX_BYTES`, `buf_reallocs_flags` | `lib.rs`: `reallocs` | same | Blood's limit includes 8 bytes behind every buffer. There are none here |
| `buf.blood`: copying arm of `buf_resize_aligned` | `lib.rs`: `copy` | same | A failure is reported to the caller, as Rust requires. Blood stops the program |
| `buf.blood`: `tune_glibc_mmap` | `glibc.rs` | same | Blood also starts it once 128 KiB were allocated in all. That would need a counter in every allocation, and smaller blocks are never mapped |
| `buf.blood`: `linux_sym_multi_threaded`, `env_has_malloc_override`, `rt_env_secure` | `glibc.rs` | same | |
| `slab.blood`: slabs for blocks of 32 and 64 bytes | none | missing | See below |
| `buf.blood`: lists of free blocks of up to 4 KiB for every thread | none | missing | See below |
| Over-aligned blocks, `BLOOD_RT_*` switches | none | not needed | `std::alloc::System` handles the alignment. The switches find errors that Rust rules out |

The small blocks are left to the system because another allocator for them gained little. The same sources of `hmd` and `htoml` with the system's allocator and with `mimalloc` 0.1.52, medians of 21 runs on a busy ARM64 Mac:

| Input | System | mimalloc |
|---|---|---|
| `hmd --html`, 12 MB of prose | 13.1 ms, 2.1 MiB | 13.2 ms, 2.6 MiB |
| `hmd --gfm`, 7 MB, mixed | 53.2 ms, 2.4 MiB | 52.6 ms, 2.9 MiB |
| `hmd --html`, 7 MB, late definitions | 61.2 ms, 3.2 MiB | 58.8 ms, 4.2 MiB |
| `htoml`, 14 MB lock file | 58.0 ms, 67.1 MiB | 54.9 ms, 65.6 MiB |
| `htoml`, 2.7 MB of settings | 18.6 ms, 21.9 MiB | 19.3 ms, 22.4 MiB |

## Test map

Only the tests about large blocks apply. The rest of these files is about the parts that are missing.

| Blood test | Rust |
|---|---|
| Darwin huge realloc boundary routes > 2 MiB cross-size resizes to copy-and-free | `src/tests.rs` |
| a host block in a non-slab class regrows by realloc, keeping its bytes, ... | `src/tests.rs`, without the 8 bytes behind the block, slabs and the count of allocations |
| explicit alignment bypasses calloc and realloc for large over-aligned blocks | `src/tests.rs` |
| an @align(32) or @align(64) block, a sanitizer or unread flags keep the copying regrowth | `src/tests.rs`: `copied_blocks_keep_their_alignment`, without the switches |
| an 8 MiB buffer regrows cleanly to 16 MiB keeping sentinels and zero guard | `src/tests.rs`, without the 8 bytes behind the block |
| tune_glibc_mmap ignores sub-128KiB allocations and latches once on Linux | `src/glibc.rs` |
| tune_glibc_mmap covers 32 MiB + guard with 2x trim and skips under sanitizers | `src/glibc.rs`, without the switches |
| env_has_prefix matches glibc malloc threshold overrides without false positives | `tests/glibc.rs`: checks what the variables do |

Additions:

- `src/tests.rs`: blocks around 32 MiB, zeroed blocks after dirty ones, a refused block, and a copy that finds no memory and leaves the old block alone.
- `tests/footprint.rs`: 32 rounds of large vectors use the same memory. With the system's `realloc` they take 220 MiB more on macOS 27, and the test fails.
- `tests/glibc.rs`: runs `heme-alloc-probe`, which asks glibc which blocks are mapped and counts the page faults of growing vectors. It is a program of its own because the test harness runs every test in a second thread, where the limits are not set. It runs on Linux only; `cargo nextest run -p heme-alloc --success-output final` shows the numbers.

Miri checks the unsafe code of `src/lib.rs` for both systems:

```sh
cargo +nightly miri test -p heme-alloc --lib
cargo +nightly miri test -p heme-alloc --lib --target x86_64-unknown-linux-gnu
```

It cannot run `src/glibc.rs`, which only calls C functions.
