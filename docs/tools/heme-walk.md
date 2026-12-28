# heme-walk

The directory walk that `hgrep`, `hfd`, `hdu` and `hloc` share: Blood's `pkg/walk`, translated by `blood2rs`. (Until it is
translated, `hgrep` uses the first port, [heme-walk-v1](heme-walk-v1.md).) Each file of Blood is
the Rust file of the same name, and every public name of Blood is public here under its Rust spelling. macOS and Linux are
supported.

`raw.rs` is written by hand: the system call `getattrlistbulk`, which `darwin_bulk.blood` declares as an `extern service`.

## Hand edits

| File | Places | Why |
| --- | --- | --- |
| `tests/walk.rs` | 3 | Test: the job in the option is changed |
| `walk.rs` | 1 | The compiler sees that only other fields change, so this needs no `unsafe` |
| `par_walk.rs` | 2 | Lint: the view itself does not change |

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `bulk_tests.blood` | `tests/bulk.rs` | 16 |
| `ignore_leaf_tests.blood` | `tests/ignore_leaf.rs` | 3 |
| `walk_tests.blood` | `tests/walk.rs` | 94 |

`tests/parallel.rs` is kept from the first port: the parallel loop finds what the serial walk finds, through the public interface alone. It
is written for the names and types of this version; what it builds and compares is the same.

## Checks

- Upstream tests: 113 of 113 on macOS ARM64, Linux ARM64 and Linux x86-64. The three limits on allocations are checked.
- `hfd` uses all of it: see the comparisons with `bfd` in [hfd](hfd.md#checks).
- Clippy without a warning on macOS ARM64 and Linux x86-64.
