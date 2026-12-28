# The thread pool, in two versions

| | `handwritten` | `translated` |
| --- | --- | --- |
| What it is | A small pool made for these programs, with Blood's rules about order, counts and widths | Blood's own runtime, translated by blood2rs |
| Who uses it | **All programs** | Nobody, unless the feature `made-pool` is on |
| Lines | 1,600 | 28,000, and 38,000 of tests |
| Queue | One, under a lock | One for each thread, without a lock, and one for all |
| `unsafe` | 15 blocks | 398 |
| Good at | Few large jobs: `hsort`, `hfd`, `hdu`, `hgrep` | Very many small jobs, and scopes inside of jobs: about twice as fast there |

Both have the same interface, `pool` and `tasks`, so the rest of the crate and the programs do not know which one runs. `docs/tools/heme-rt.md` has the measurements and says why the first one is used.

The second one is kept because it shows what Blood's design costs and gives. A normal build does not compile it, and no crate turns the feature on.

## `translated`

- The files next to this directory's `mod.rs` are output of blood2rs, one for each file of Blood (`pool` is `rt/sync.blood`, `scopes` is `tasks.blood`, `part` holds single functions of other files). The changes made by hand are listed below.
- `system`: by hand. Calls of the system, the words of a thread and of the process, and the records behind the addresses that Blood uses.
- `api`: by hand. The interface that both versions have.
- `tests`: the upstream tests, translated. Those of the pool need a process of their own, so use `cargo nextest`.
- `models`: small programs for loom, which tries every order in which their threads can run. `breaks.py` writes versions with one mistake each, which the models have to find.

```sh
cargo nextest run -p heme-rt --features made-pool
RUSTFLAGS='--cfg loom' LOOM_MAX_PREEMPTIONS=3 cargo nextest run -p heme-rt --features made-pool --cargo-profile release --lib -E 'test(translated::models)'
```

`.github/workflows/threads.yml` runs both when something changes that they stand on, and once a week, then also the versions with a mistake.

### Changed by hand after the translation

- Who waits for a place in a scope, and the rescue thread after a trap, sleep on the lower half of a 64-bit word. Blood reads that half as 32 bits. Rust and LLVM do not allow this while others write all 64, so here the program reads
  the whole word and only the kernel looks at the half (`LowerHalf` in `system/os.rs`, two places in `pool.rs`). Miri counts what the kernel does, too, and still reports it.
- The table of mounts is read only when `/sys/fs/cgroup` is not the root of all control groups (`cgroup_plain_mount`). The kernel writes this table for each reader, which took a tenth of the time of a short program. What the pool learns is the same.
- The thread that watches the pool waits 5 ms before its first pass, unless somebody asks for one (`RESCUE_FIRST_NS`). A program that ends earlier does not read the load of the system, six files, and this thread takes no memory. Until then it is there, as in Blood, and answers.
- The start of the pool calls `heme_alloc::threads_start`. In Blood the allocator asks the pool (`pool_state() != POOL_IDLE` in `tune_glibc_mmap`).
- The first start of the pool does not write zeroes over a page that the system has just given, which holds zeroes.

### What it cannot do

- **Go on after a trap in a job.** Blood can clean up after one when its runtime is a guest in another program. That part, 66 functions, is not translated, and 92 upstream tests wait for it. A path that leads there ends the process with
  `heme-rt: ... is not translated`. A panic of a task goes on in the owner of the scope, as with the other version.
- **What v0.0.25 of Blood has added to that part.** The rest of this directory is on v0.0.25.
  - Marks on the queue for all threads and on the table of scopes while they change (`INJ_DIRTY_OFF`, `SCOPE_META_DIRTY_OFF`). Only the recovery reads them: it ends the process when a trap came in the middle.
  - `unwind_pool_quiesced_meta_ok` asks for `POOL_EXT_ACTIVE_OFF`, which is counted here, and frames of runs above the target depth are taken down first.
  - `unwind_cleanup_pop` and `unwind_cleanups` end the process at a circle in their list and after 4,096 steps.
  - Words of a thread that are cleared (`tls_clear_dispatch_words`), and a second trap while the start of a blocking thread is taken back, which ends the process (`blocking_spawn_guarded`).
  - Locks that are taken and entered for the recovery in one step (`mutex_lock_linked` and others). Here nothing is entered.
- **Check the life of a `CancelToken`.** Here it is the address of a scope, as in Blood, and using it after the scope has closed is undefined. Blood's compiler finds that, Rust's does not. The token of `handwritten` can be kept.
- `term_wake_open_and_term_wake_close_serialize_..`, a test of `heme-rt`, fails now and then on Linux with this version. It counts the open files of the process, and the rescue thread opens one for a moment.
