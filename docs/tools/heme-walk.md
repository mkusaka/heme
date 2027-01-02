# heme-walk

The directory walk that `hgrep`, `hfd`, `hdu` and `hloc` share: Blood's `pkg/walk`, translated by `blood2rs`. Each file of Blood is
the Rust file of the same name, and every public name of Blood is public here under its Rust spelling. macOS and Linux are
supported.

`raw.rs` is written by hand: the system call `getattrlistbulk`, which `darwin_bulk.blood` declares as an `extern service`.

## Blood v0.0.28

`Walk` now owns `Options` and exposes both `next` and `next_raw`; roots and entry paths are `OsPath` values. The gitconfig scanner uses `heme_git::git`'s translation of `git.config` rather than parsing config a second way. Multi-root walks share a 16 MiB budget for ancestor probes, exclude paths and ignore-file outcomes.

The six `std.BTreeMap` operations walk uses are ported by hand from `std/btree/btree.blood`. `gen.py` names this map `AncestorMap` in walk. It keeps the 32-slot slabs, recycled node and child arenas, dense values with owner indices, four-vector swap-remove scan, and bottom-up splits and merges on a fixed stack. The implementation now lives in `heme-rt/src/btree.rs`, shared with Markdown. Walk and its probe counters use binary search for wide keys; Markdown also uses the small-key search. The set, range and iterator APIs and the full std test suite are not ported here. No Rust collection replaces the tree. The extra tests cover stale slab slots and repeated multi-level splits, merges and reuse.

## Hand edits

| File | Places | Why |
| --- | --- | --- |
| `tests/walk.rs` | 6 | Mutate the job in the option; give the fault-injection layer owned names; check visible bytes and retained spare capacity directly because Rust `Bytes` is the backing `Vec` and cannot hide its capacity like Blood. The cache compaction assertion is unchanged. |
| `par_walk.rs` | 3 | Lint: the view itself does not change |

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bulk_tests.blood` | `tests/bulk.rs` | 16 |
| `ignore_leaf_tests.blood` | `tests/ignore_leaf.rs` | 3 |
| `walk_tests.blood` | `tests/walk.rs` | 107 |

`tests/parallel.rs` is kept from the first port: the parallel loop finds what the serial walk finds, through the public interface alone. It
is written for the names and types of this version; what it builds and compares is the same.

## Checks

- v0.0.28: 126 upstream tests translated, none omitted. `gen.py walk` reported zero messages; `edits.py check walk` found zero differing lines.

Previous pin:
- `hfd` uses all of it: see the comparisons with `bfd` in [hfd](hfd.md#checks-v0028).
- Clippy without a warning on macOS ARM64 and Linux x86-64.
