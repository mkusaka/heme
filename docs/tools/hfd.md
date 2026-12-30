# hfd

Port of Blood `bfd` 0.1.5 (`apps/bfd`) at the pinned commit, translated by `blood2rs`: a file finder with the command line of
fd 10.5. Each file of Blood is the Rust file of the same name. `Cargo.toml`, the head of `src/lib.rs`, and `src/bin.rs` are
written by hand. The walk is [heme-walk](heme-walk.md), `--tracked` reads the index with [heme-git](heme-git.md), patterns use
[heme-regex](heme-regex.md), and the command line is `std/cli` ([heme-cli](heme-cli.md)).

## Blood's design

- Every directory is opened relative to its parent and listed once. Kinds come from `d_type`, and ignore files are noticed in
  that same listing.
- On macOS a search that needs metadata lists with `getattrlistbulk(2)`. On Linux the kernel's records are filtered and
  formatted in one pass over the chunk (`write_linux_dent_batch`).
- Cheap tests come first: kind, extension, pattern, then metadata.
- With `-L`, both walks check the opened directory's file identity against its ancestors and skip descent if the identity is unavailable.
- `-j 1` is a depth-first walk (`serial.rs`). Otherwise work-stealing workers format into buffers of their own (`par_walk.rs`).
- Patterns stay as cheap as they can: substring search, specialized globs, and a DFA.

## Behavior worth knowing (same as bfd)

- `--color` highlights the matched text and ignores `LS_COLORS`.
- `-x` and `-X` run after the walk with an empty stdin. With several threads, `-L` makes the order of results differ from run
  to run, and so the order of the arguments of `-X`.
- `--path-separator` also maps paths passed to `-x` and `-X`, after placeholder extraction. The parent's scoped SIGPIPE guard preserves the inherited disposition for children.
- `--help`, `-h` and `--completions bash` all print the same page.
- `-S1z` is a bare usage error, but `-S 1z` names the bad value.
- `-j1 -C DIR -p PATTERN` matches against the caller's directory, not `DIR`. Without `-j1` it uses `DIR`.
- `a++` is a possessive repeat, not the nested repeat fd reads.

## Differences

- The help says that the program is written in Rust.
- There is no Windows build. `--self-update`, mentioned in upstream's changelog, does not exist in the pinned binary either.

## Hand edits

| File | Places | Why |
| --- | --- | --- |
| `serial.rs` | 25 | Borrows |
| `par_walk.rs` | 9 | Borrows |
| `main.rs` | 1 | Name of the port |
| `tests/exec.rs` | 4 | Check the requested SIGPIPE handler and wrap the platform calls to query, set and restore it in `unsafe` |
| `tests/output.rs` | 3 | Test: a directory that this crate has in the place of the sources of bfd |
| `tests/tracked.rs` | 2 | Test: `git` runs without the settings of the user and the machine |
| `tests/walk.rs` | 3 | Test: tells what failed; the test failed once and nobody knows why |
| `tests/walk.rs` | 1 | Test: both ends hand on the descriptor |
| `tracked.rs` | 1 | A view of a buffer |

A buffer that is away looks empty to whoever reads it. For each place, this runs meanwhile, with all that it calls:

- serial.rs flush, sink.buf and sink.stage: write_chunk (mode, captured, epipe, io_err). Back in the next line.
- serial.rs walk_root, disp: stream_dir, slab_dir, drain_linux_chunk, apply_dir_ignore (full), consider (its `disp` is the argument), flush, push_kid, write_chunk. Back behind the `if`; what returns inside returns to that place.
- serial.rs drain_linux_chunk, dent: flush, push_kid, write_chunk. Both loops end at the one line that puts it back.
- serial.rs stream_dir, dent: consider, flush, push_kid, write_chunk. Only without a plan for Linux, so drain_linux_chunk, which reads it, never runs. All `break 'try_6` end in front of the line that puts it back.
- serial.rs slab_dir, names, twice: flush, push_kid, write_chunk, and consider in the second. Back before both `return`s, and behind the loop.
- par_walk.rs emit_and_queue_slab_items, names: consider_dir_entry. No return in the loop; back behind it.
- par_walk.rs scan_open_dir_fast_no_ignore, dent_buf: consider_dir_entry. As in stream_dir, with drain_linux_par_chunk.
- par_walk.rs scan_open_subdir, cached_dig0/1: drain_linux_par_chunk. Back in the next line, to the same slot.

`takes.py` works this out from the Rust source again at every assembly. It stops when such a function names the buffer, or when
a `return`, `?`, `break` or `continue` leaves the part before the buffer is back.

`raw.rs` has the two calls that the tests declare (`mkfifo`, `mknod`).

## Test map

| Upstream | Rust | Tests |
| --- | --- | --- |
| `exec_tests.blood` | `tests/exec.rs` | 9 |
| `output_tests.blood` | `tests/output.rs` | 34 |
| `owner_tests.blood` | `tests/owner.rs` | 5 |
| `pattern_tests.blood` | `tests/pattern.rs` | 62 |
| `tracked_tests.blood` | `tests/tracked.rs` | 18 |
| `walk_tests.blood` | `tests/walk.rs` | 74 |

One test needs a machine that is not overloaded: "-x runs results across -j workers instead of one at a time" allows 1.2 s for
24 commands of 0.1 s.

## Checks (v0.0.28)

All 202 upstream tests translated. During the shared upgrade, an isolated macOS ARM64 build used the previous `heme-regex` and exposed `OsPath::from_owned_bytes` outside runtime tests. Targeted Clippy, the bconform suite and all 20 CLI tests passed there (CLI rerun with normal SIGINT disposition). Of 202 upstream tests, 201 passed. The unoptimized test build exceeded the 1.2 s limit above; the assertion is unchanged.

## Checks (v0.0.25)

- Upstream tests: 193 of 193 on macOS ARM64, Linux ARM64 and Linux x86-64. The tests beside them, which start the program, pass on all three
  too: `tests/cli.rs`, and the 89 cases of upstream's `bconform` suite in `tests/suite.rs`.
- `heme-conformance --live hfd`: 402 of 402 on all three.
- Random comparison with `bfd` on trees, ignore files, options, regexes, Git indexes and damaged indexes, without a difference: 8,500 runs
  on macOS and 11,500 on each Linux, 3,000 of them with names that are not UTF-8. With `-L`, `-X` and several threads the order of the
  arguments changes from run to run in `bfd` too, so there the words are compared and not their order.
- 870 values of options with white space of ASCII and of Unicode around them, without a difference. Blood trims only that of ASCII.
- 168 runs of hfd and hsd with closed standard streams on each of the three: the exit codes are those of Blood.
- Every vector operation that hfd uses gave the same results as Blood on macOS ARM64.
- Clippy without a warning on macOS ARM64 and Linux x86-64.

## Performance (v0.0.25)

Instructions against `bfd` in 135 cases on macOS ARM64, 17 of them with names and patterns that are not ASCII, with the release
profile of this repository: none takes more than 1.10 times as many. Counts of a search vary by a third from run to run in both
programs, so the cases over the limit in the first five runs were run 15 to 21 times more: 0.93 to 1.00. Peak memory is at
most 1.02 times that of `bfd`. Starting about 217 children with 60 variables in the environment takes 1.04 times the instructions.
