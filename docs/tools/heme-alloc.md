# heme-alloc

Two memory allocators as a library:

- `Heap` is the system's allocator with the rules that Blood's runtime (`std/rt/buf.blood`) has for large blocks.
- `SmallHeap` adds Blood's allocator for small blocks (`std/rt/slab.blood` and the lists of free blocks in `buf.blood`). It is for programs in which `malloc` and `free` take much of the time.

## Usage

```toml
heme-alloc = { path = "../heme-alloc", version = "0.1.0" }
```

One line in the program, not in a library:

```rust
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap; // or SmallHeap
```

## `Heap`

| System | Rule | Why |
|---|---|---|
| macOS | A block that is larger than 2 MiB before and after a change of size is copied to a new one | The system resizes such a block in place. Once it is freed, a block of another size does not use its pages again, and memory grows |
| Linux with glibc | The first block of 128 KiB or more calls `mallopt`: blocks of up to 32 MiB stay on the heap (`M_MMAP_THRESHOLD`), and up to 64 MiB of free heap is kept (`M_TRIM_THRESHOLD`) | A growing vector stays in place and its pages are used again, without new page faults |
| Others, musl included | None | |

Everything else goes to the system unchanged. `SmallHeap` has the same rules for its large blocks.

- **It is worth it for programs that build several large vectors.** While a block is copied, both exist, so a program that builds a single vector has a higher peak: a vector that doubles needs one and a half times its new size for a moment.
- `mallopt` is not called if another thread runs, if glibc cannot tell (before 2.32), or if the user set `MALLOC_MMAP_THRESHOLD_`, `MALLOC_TRIM_THRESHOLD_` or `GLIBC_TUNABLES`. A program that starts its threads first is therefore not tuned.
  The programs that use the crate are: `htoml` has no other threads, `hsqlite` starts one only for very deep expressions, and `hgrep` makes a block of 128 KiB before its first worker in every mode that was looked at (search, count, sorted, a list of patterns, `--files`).
- `mallopt` is not called either once the pool of tasks of `heme-rt` has started (`threads_start`), as in Blood. With the limits fixed, lists that the threads have outgrown stay on the heaps of these threads: `hdu -0` needed 1.14 to 1.44 times the memory of Blood with four workers, and needs 0.94 to 0.99 times without.
- Musl is left out when the crate is compiled, so nothing there refers to `mallopt`.

### Where large blocks start

glibc puts 16 bytes in front of a block. One of 128 KiB or more that gets a mapping of its own therefore starts 16 bytes into a page. An AMD EPYC 7763 (Zen 3) copies to that place, and only to that
one, very slowly. Measured with `pread` of 256 KiB from a cached file, at all 256 multiples of 16 in a page, on two machines:

| Start in the page | Speed |
|---|---|
| 16 bytes (`0x010`) | 3 GB/s |
| 0 bytes | 18 to 19 GB/s |
| 64 bytes (`0x040`) | 18 to 19 GB/s |
| The other places | 14 to 20 GB/s |

On an EPYC 9V45 (Zen 5) the place costs a fifth of the speed, 26 instead of 33 GB/s. It concerns programs that start threads before their first large block, because the limits above are not set then.
It was seen in `hwc` with files of 90 MB; the other tools were not looked at one by one.

Blood avoids the place for most of the blocks of `bwc`, but not on purpose. It does not call `mallopt` before the threads start. Its threads take small blocks from their own slabs, so their first call
of `malloc` is the one for 512 KiB, and on x86-64 glibc then seems to serve it from the new heap of the thread. The block of the main thread is slow in Blood too, and on Linux ARM64 all of them start at `0x010`.
In Rust a thread has asked for small blocks before.

Three remedies were looked at, and none is used:

| Remedy | Result |
|---|---|
| Call `mallopt` once 128 KiB were asked for in all, as Blood does | Without effect: `hwc` has asked for 9 to 21 KB when its first thread starts, `bwc` for 9 to 13 KB |
| Call `mallopt` right before the first thread | `hfzf` took 7 to 12% longer on a Xeon 6975P-C |
| Ask for blocks of 128 KiB or more with `posix_memalign` at a multiple of 64 | The blocks start at `0x040` and still grow without a copy, but `htoml` took 6, 15 and 17% longer in three of its six workloads on an EPYC 9V74, the same in each of three rounds |

## `SmallHeap`

| Blocks | Where they come from |
|---|---|
| Up to 16, 32, and 64 bytes | Slabs of 16 KiB, which come in chunks of 1 MiB from `mmap`. A slab belongs to the thread that carves it |
| 65 to 4,104 bytes, in 13 classes | The system, with the size of the class |
| Larger ones, and those with an alignment of more than 16 | `Heap` |

A thread keeps the blocks that it frees in one list for each class, at most 202 KiB in all, and next to it up to 4,096 blocks of 16 bytes with a few lists that are set aside. A list that is full gives half of its blocks back. A block that another thread carved is never kept: it is counted in its slab, and the slab is used again or given back once all of its blocks are free. When a thread ends, it gives back all that it keeps.

It exists for 64-bit Unix. On other systems it is `Heap`.

The feature `scrub` is Blood's `BLOOD_RT_SCRUB`. It fills free blocks with a pattern and stops the program when a block is freed twice or was written to after its `free`.

### Which programs use it

Only those for which a measurement shows a gain. Multiples of Blood on macOS 27 (ARM64), geometric means over all cases of the sweep of each program:

| Program | Cases | Instructions, `Heap` | Instructions, `SmallHeap` | Peak memory, `Heap` | Peak memory, `SmallHeap` | Uses |
|---|---|---|---|---|---|---|
| `hjq` | 714 | 1.043 | 0.946 | 0.859 | 0.877 | `SmallHeap` |
| `hsqlite` | 261 | 0.854 | 0.821 | 0.769 | 0.857 | `SmallHeap` |
| `htoml` | 410 | 0.905 | 0.910 | 0.934 | 0.982 | `Heap` |

`hsqlite` and `hjq` use `SmallHeap`.

In `hsqlite`, `json_object` with `json_extract` went from 0.97 to 0.79 and `printf` from 0.92 to 0.77. The largest increase of memory is 12 MiB, from 131 to 143.

With `Heap`, 261 of the 714 cases of `hjq` need more than 1.10 times the instructions of Blood. With `SmallHeap` 20 do. The figures of `hjq` for `SmallHeap` are of a build that uses `PushGrown` (see below), those for `Heap` of one without it.

`hsed`, `hawk`, and `hsort` were compared on 6 to 9 inputs each. The instructions are about the same and the peak memory is slightly higher, so they stay on `Heap`. They allocate a few large blocks or use the same ones again.

`SmallHeap` can take more memory than `Heap` where a `Vec` grows: the size of a block is rounded up to its class, and a `Vec` that doubles does not know about the rest of it. Blood asks for the capacity of the whole class. Converted programs do the same with `PushGrown` of `heme-rt`.

## Effect of the rules for large blocks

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
| `slab.blood` | `small/slab.rs` | same | Function by function. The comment of each function names the one in Blood. `slab_trim_pool` and `SLAB_KEEP_WORKER` are missing: Rust programs have no pool of the runtime, and every thread has the limit of an ordinary one |
| `buf.blood`: `class_of`, `alloc_size`, `cache_*`, `block_new`, `block_release`, `buf_free_bytes`, `buf_flush` | `small/cache.rs` | same | Without the 8 guard bytes behind every buffer |
| `buf.blood`: `box_alloc_16`, `box_free_16`, `box_*_16` | `small/cache.rs` | same | `box_free_16_batch` and `box_drop_bin_tree_16` are missing: they serve `drop` in generated code, and `GlobalAlloc` frees one block at a time |
| `buf.blood`: `buf_resize_aligned`, `buf_resize_take_warm`, `buf_resize_realloc` | `small/cache.rs`: `resize` | same | |
| `buf.blood`: `rt_latch_slow_free` | `small/cache.rs`: `share` | same | As in Blood, a free asks for the owner of a slab only after a second thread has kept a block |
| `buf.blood`: `BLOOD_RT_SCRUB` | feature `scrub` | same checks | Chosen when the program is built, so that the test of the switch costs nothing |
| `buf.blood`: `buf_cap`, `buf_class_span` | `heme-rt`: `PushGrown` | elsewhere | The capacity is up to the `Vec`, not to its allocator |
| Over-aligned blocks | none | not needed | `std::alloc::System` handles the alignment |
| `BLOOD_RT_NOCACHE`, `BLOOD_RT_GUARD`, profiler | none | missing | `Heap` is the allocator without the lists. Tools for native programs do the rest |

Most programs leave the small blocks to the system because another allocator for them gained little. The same sources of `hmd` and `htoml` with the system's allocator and with `mimalloc` 0.1.52, medians of 21 runs on a busy ARM64 Mac:

| Input | System | mimalloc |
|---|---|---|
| `hmd --html`, 12 MB of prose | 13.1 ms, 2.1 MiB | 13.2 ms, 2.6 MiB |
| `hmd --gfm`, 7 MB, mixed | 53.2 ms, 2.4 MiB | 52.6 ms, 2.9 MiB |
| `hmd --html`, 7 MB, late definitions | 61.2 ms, 3.2 MiB | 58.8 ms, 4.2 MiB |
| `htoml`, 14 MB lock file | 58.0 ms, 67.1 MiB | 54.9 ms, 65.6 MiB |
| `htoml`, 2.7 MB of settings | 18.6 ms, 21.9 MiB | 19.3 ms, 22.4 MiB |

## Test map

### `slab_tests.blood`, `slab_torture_tests.blood`

29 of the 36 tests of the slabs and all 5 torture tests are ported under their names, in `src/small/slab_upstream_tests.rs`, `src/small/cache_upstream_tests.rs`, and `src/small/torture_tests.rs`. The others are:

| Blood test | Why it is not ported |
|---|---|
| slab_retire caps pool workers at SLAB_KEEP_WORKER and slab_trim_pool abandons SLAB_FULL and excess kept slabs | There is no pool of the runtime |
| the runtime root keeps each subsystem on its own 64-byte line, ... | The layout of the memory of Blood's runtime. The variables are ordinary `static`s here |
| RtRoot slots are aligned, in bounds, and pairwise disjoint | the same |
| RtTls is 512 bytes aligned 16 with distinct 8-byte-aligned slots and reserved tail | the same, for `thread_local!` |
| TLS_FLAG_EXT_512 is a single high bit disjoint from CACHE_ALLOC_FAST_MASK and low-32 flags | the same |
| RtTls TLS_FLAG_EXT_512 survives resets and spawn with zeroed tail | the same |
| box_free_16_batch frees over 64 blocks plus null sentinels and preserves depth | The function is missing, see above |

The parts of ported tests that are about pool workers are left out as well. The torture tests run in the test's own process and not in a child.

### `buf_tests.blood`, `buf_realloc_tests.blood`

The tests about blocks are in `src/small/slab_block_tests.rs` and `src/small/cache_upstream_tests.rs`, under their names. The tests about `Vec`, `str`, `Bytes`, and `Box`, about `BLOOD_THREADS`, and about the profiler have no counterpart here. Those about large blocks are:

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

It checks `SmallHeap` in the same way, one test after the other because each takes minutes, with and without `--features scrub`. Under Miri the threads and rounds of the torture tests are fewer, and the tests that start the program again are left out.
