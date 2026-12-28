# heme-walk-v1

The first port of the walk. It stays until `hgrep`, `hdu` and `hloc` are translated; then it goes away. New code uses [`heme-walk`](heme-walk.md).

The directory walk that `hgrep`, `hfd`, `hdu` and `hloc` share. It is a Rust port of Blood's
`pkg/walk` at the pinned commit. macOS and Linux are supported.

## Use

Add the crate to the tool:

```toml
heme-walk = { path = "../heme-walk", version = "0.1.0" }
```

Paths, names, patterns and ignore files are bytes (`&[u8]`, `Vec<u8>`). A path "cstr" is a
`Vec<u8>` that ends with a NUL, so that it can be opened in place. System errors are an `Errno`.

### Serial walk

```rust
let mut opts = heme_walk::RawOptions::new([&b"."[..]]);
opts.global_ignore = heme_walk::resolve_global_ignore_env();
let mut walk = heme_walk::RawWalk::new(opts);
for entry in walk.by_ref() {
    // entry.path, entry.rel, entry.name, entry.kind, entry.depth
}
for path in walk.all_errors() {
    // a path that could not be read
}
```

A directory is yielded before it is listed.

### One directory

`list_dir_raw(&dir, cfg, keep_file, &mut dent_buf, &mut names, &mut items)` lists an open `DirFd`.
The names are in one buffer and each `RawDirItem` points into it (`item.name(&names)`). The result,
a `DirMeta`, says which git and ignore files are there. Pass the same buffers again for the next
directory. With `cfg.want_meta`, macOS fills `item.meta` while listing; check `meta.present`, and
call `dir.fstatat` when it is false.

`DirCursor` streams the raw records instead. A clone of it reads the same chunk again, `rewind_chunk`
goes back to the start of the chunk, and `is_last_chunk` tells on macOS that no other one follows.
`DirMeta::record` notes the ignore files among the names. In the same way, `bulk_try_first_chunk`,
`bulk_read_dir_chunk` and `bulk_decode_rec` read `getattrlistbulk`.

### Ignore rules in a tool's own loop

1. `build_root_ignore_with_tool_options` returns the `RootIgnore` of a root. It is immutable and
   can be shared by threads. `add_custom_ignore_bytes` adds an `--ignore-file` before that.
2. `DirIgnore::root(root_ig.in_repo)` holds what the directories below add. Call
   `extend_dir_ignore_with_tool_options` for each directory whose `DirMeta` names an ignore file.
3. Ask `root_ig.entry_verdict(&dig, parent_rel, name, kind, &mut scratch)` for each entry, and call
   `scratch.reset()` before each. `Some(true)` ignores it, `Some(false)` is a `!` rule, which also
   shows a hidden entry (`hidden_allowed`), and `None` is no match.

A serial walk calls `dig.checkpoint()` before it extends the rules and `dig.rollback(&mark)` when
the directory is done. A parallel walk stores a `DirIgnore` in a `DigBank` and puts the id in the
job, so that all children share one copy: `publish_dig` with the number of jobs, then `resolve_dig`
once in each job.

`resolve_global_ignore_vars` finds the global gitignore with the variables of a function instead of the
environment of the process.

`ToolIgnore` selects `.rgignore` (`hgrep`, `hloc`) or `.fdignore` (`hfd`).

### Parallel walk

```rust
let plan = heme_walk::compute_fd_plan(0);
let config = StealConfig { workers: plan.workers, deadline: None };
let shared = StealShared::new(vec![DirJob::root(b".", 0, 0, true)], 1, config);
std::thread::scope(|scope| {
    for _ in 0..plan.workers {
        scope.spawn(|| {
            let mut worker = StealWorker::new(plan.pin_budget);
            let (mut current, mut children) = (None, Vec::new());
            while let Some(mut active) = worker.next_job(&shared, current.take(), || {
                // flush the output before the worker waits
            }) {
                let parent = active.parent_dir.as_ref();
                let dir = active.job.open(&root, parent, &worker.pins, false);
                detach_job_pin(&mut active.job, &mut worker.pins);
                match dir {
                    Err(_) => drop(shared.finish_dir()),
                    Ok(dir) => {
                        // list `dir`, and push `active.job.child(..)` for each directory
                        let depth = active.job.depth;
                        current = worker.dispatch_children(&shared, depth, dir, &mut children);
                    }
                }
            }
            worker.close(current)
        });
    }
});
let (next_ticket, not_visited) = shared.finish();
```

The children go in the reverse of the order in which they should be visited. `known_dev` and
`pre_own_dsize` of a job are free for the tool.

### Globs

`Glob::parse` reads one `--glob` or `-E` pattern. `excluded` and `exclude_verdict_entry` treat a
list as excludes, `allowed` and `allowed_entry` as includes. `glob_at_bytes` and
`glob_at_bytes_with` match one pattern without a `Glob`.

## Port map

| Blood | Heme | State | Note |
| --- | --- | --- | --- |
| `walk.blood` | `walk.rs` | same, except below | The options, the depth-first step, the plan of the root's ignore files, the global gitignore. |
| `walk.blood`: `Walk` | none | left out | This is the same walk over Blood's replaceable file system (`std.sys.Fs`), for its in-memory tests. No tool creates one outside tests. Its tests run on `RawWalk` and a temporary tree. |
| `walk.blood`: `lower_ascii_into` | `to_ascii_lowercase` | replaced | The standard library does the same. |
| `walk/paths.blood` | `walk/paths.rs` | same | Includes the sort by eight-byte prefixes. |
| `raw_walk.blood` | `raw_walk.rs` | same, except below | |
| `raw_walk.blood`: `list_dir_linux_chunk` | `Lister::add_chunk` | same | One decoder for both systems. The record layout is a constant, so there is no dispatch to skip. |
| `std.sys.Fs.resolve` | `resolve_path` in `walk/paths.rs` | same | It keeps the case of the names as they were written. `realpath(3)` changes it on macOS, and then a rule of a parent directory can miss the root. |
| `par_walk.blood` | `par_walk.rs` | same | `DigBank` holds Blood's `SlotMap`, and `StealShared` its `Channel`, as a `Mutex` and a `Condvar`. |
| `darwin_bulk.blood` | `darwin_bulk.rs` | same | |
| `glob.blood` | `glob.rs` | same | |
| `glob/class.blood`, `glob/match.blood` | `glob/class.rs`, `glob/match.rs` | same | Byte searches use the `memchr` crate. |
| `ignore.blood`, `ignore/*.blood` | `ignore.rs`, `ignore/*.rs` | same | The key maps are `HashMap` with a short hash. |
| `std.os` (`DirFd`, `DirCursor`, `DirPinPool`) | `os.rs` | same, except below | The pool has no lock, because it belongs to one worker. |
| `std.os.DirCursor.read_chunk` on macOS | `DirCursor::fill` | changed | The kernel says in the last word of the buffer that the directory has ended, which saves the empty read that Blood does for each directory. |
| `std.simd`, `std.bytes` | `simd.rs` | same | On [`heme-simd`](heme-simd.md). |
| Windows paths (`PathFlavor.Windows`) | none | left out | Heme does not run on Windows. |

## Test map

| Blood | Tests | Heme | Ported | Not ported |
| --- | --- | --- | --- | --- |
| `walk_tests.blood` | 94 | `walk_tests.rs` | 92 | 2 |
| `bulk_tests.blood` | 16 | `bulk_tests.rs` | 16 | 0 |
| `ignore_leaf_tests.blood` | 3 | `ignore_leaf_tests.rs` | 3 | 0 |

Not ported:

* "Walk honors DirEntry.hidden": the hidden attribute of an entry exists only on Windows.
* "std.tasks.run_workers handles zero, one, …": it tests Blood's thread pool. Heme uses
  `std::thread::scope`.

Ported without some of their checks:

* The assertions on Windows paths in "Windows backslash separators, …", "DirJob.child_in and
  excluded_bytes_in …", "nested .gitignore and MK_PATH_PREFIX …", "leaf_of_bytes_in handles Windows
  DriveRel …", "leaf_of_bytes_in collapses …", "pure fast paths …" and "glob_at_bytes_with default …".
* "opts.sorted = false respects virtual MemFs …": there is no virtual file system to isolate.
* "lower_ascii_into SIMD paths …" and "Unicode: lower_ascii_str …" check the standard library.
* "ignore files skip FIFOs, …": `read_ignore_file_fs` belongs to `Walk`; `read_ignore_path_bytes`
  is checked.
