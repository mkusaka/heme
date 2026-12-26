# hsed

Port of `bsed` (`apps/bsed`, which uses `pkg/regex`). The reference is Blood v0.0.23, which itself
targets `LC_ALL=C` GNU sed 4.9.

## Blood's design

- All `-e` and `-f` sources become one script. Each source except the last ends on its own line, and
  text or a regex may not run across that boundary.
- Ten whole-buffer "fast plans" cover common scripts (literal chains, `y`, `/re/d`, line slices, one
  `s`, pair joins, ...). Everything else runs on an instruction VM with pattern and hold space.
- Regexes match bytes. A pattern is translated to `pkg/regex` syntax and picks the cheapest engine: a
  literal search, a bare anchor, a class table, a pivot byte, a DFA, or a backtracking PCRE engine
  for backreferences. The DFA gives POSIX leftmost-longest spans; captures come from a Pike VM.
- Single threaded. Input is read in 256 KiB blocks. SIMD is used for byte searches.
- `-i` writes a sibling temporary (mode 0600, then the original's mode), syncs it, renames it, and
  syncs the directory.

## Port map

"Same" means the same algorithm and structure in Rust. The reasons for replacements follow below.

| Blood (`apps/bsed`) | Heme (`src`) | State |
|---|---|---|
| `main.blood` | `main.rs` | same |
| `parser.blood`, `types.blood` | `script.rs` | same |
| `bre/parse.blood`, `bre/translate.blood` | `translate.rs` | same |
| `bre/compile.blood` | `regex.rs`, the detectors in `translate.rs` | same |
| `bre/match.blood`: search, captures | `regex.rs` | same; block search added (1) |
| `bre/match.blood`: replacement, case conversion | `subst.rs` | same |
| `bre.blood` (`BrePivotPair`, `BreClassPlus`) | `translate.rs` (`Pair`), `regex.rs` (`Run`) | same |
| `vm.blood`, `vm/addr.blood`, `vm/io.blood` | `vm.rs` | same |
| `io.blood` | `io.rs`, `sys.rs` | same |
| `fast.blood` | `fast/mod.rs` | same; block search added (1) |
| `fast/plan.blood` | `fast/plan.rs` | same, all ten plans |
| `fast/scan.blood`, `fast/scan/icase_chain.blood` | `fast/chain.rs`, `needle.rs` | search replaced (2) |
| `fast/scan/translit_filter.blood` | `fast/translit.rs`, `fast/filter.rs`, `fast/slice.rs` | same; tables (3) |
| `fast/subst.blood` | `fast/subst.rs` | same |
| `fast/pipeline.blood` | `fast/pipeline.rs` | same |
| `std.simd` | [`heme-simd`](heme-simd.md), `simd.rs` | 64 bytes at a time |
| `pkg/regex` | `heme-regex` | same |
| none | `entry.rs` | C entry point that keeps closed standard streams unusable |

1. A pattern that cannot match a newline is searched over the whole block instead of line by line,
   unless it has line anchors or a required literal to jump to, which Blood uses in every case. The
   lines found are the same.
2. `memchr::memmem` searches for case-sensitive literals. Searches without case use one loop
   (`needle.rs`) that compares the two rarest bytes at 64 positions at once, like Blood's
   `fast_icase_find_from`, but without a separate version for each caller.
3. A `y` that moves more than one run of bytes looks all of them up in a 256-byte table with NEON.
   Blood does this byte by byte. On x86-64 up to six runs are shifted and the rest goes byte by byte,
   and in a default build class masks test each range, because SSE2 has no byte shuffle.

`sys.rs` is the seam that Blood's effect layers are: test builds send the standard streams, file names and
the steps of an in-place edit to a fake.

## Behaviour kept from Blood

- `D` restarts the script without printing queued `a`/`r` text first.
- `q` on an unterminated last line adds the newline.
- With backreferences the match is chosen in PCRE priority order, not leftmost-longest, and a
  quantifier after `\<` or `\>` binds to half of the assertion only.
- A runtime error discards output that was still buffered.
- `-i` replaces a symlink with a regular file and breaks hard links. Setuid bits are dropped.
- `--debug`, `--follow-symlinks`, `--sandbox` and `-b` are unknown options.

## Differences

- The temporary of `-i` is called `.NAME.heme-tmp-PID-N`.
- A standard stream that is closed at start fails when it is used, as in Blood. In Blood a file
  opened later can take the free number, so `bsed 'w out' t >&-` prints into `out` and
  `bsed -i 'w /dev/stdout' t >&-` into the edited file, both with status 0. The same happens with
  `bsed -i 'w /dev/stderr' t 2>&-`. hsed reports a write error
  and leaves the files alone.
- With standard input closed, naming `/dev/stdin` gives "Permission denied" instead of "Bad file
  descriptor". The status is the same.
- A read error in the middle of an input says `read error on NAME` or just `read error`, depending on
  whether a whole-buffer plan ran. The two programs do not use plans for exactly the same scripts.

## Test map

All 47 of Blood's tests are ported, one Rust test each, with the same inputs and expectations.

| Blood | Tests | Rust (`src/tests`) | Ported |
|---|---|---|---|
| `bsed_tests.blood` | 42 | `cli.rs` 3, `language.rs` 16, `fast.rs` 5, `files.rs` 4, `in_place.rs` 8, `seeded.rs` 6, tables in `tables.rs` | 42 |
| `posix_tests.blood` | 5 | `posix.rs` | 5 |

Parts of these tests that differ:

- The program is called `hsed`, and its temporaries `.heme-tmp-`.
- Files are real ones in a temporary directory instead of Blood's file system in memory.
- Blood's power-cut test runs on its simulated disk. `disk.rs` replays the recorded steps of the edit up
  to every point, with the last changes to names lost and unsynced text missing.
- The seeded tests go through 16 fixed seeds with a generator of their own, so the inputs are not the ones
  Blood's runner draws.
- Left out: a file system that does not know a file's mode (`stat` always does here), and the error for an
  invalid number of a `w` file, which is a plain index into a `Vec` and panics instead.

## Checks

- `conformance/cases/hsed.toml`: 898 cases, taken from the tables in Blood's tests plus command
  line, file, `w`/`r`/`R`, in-place, NUL and non-UTF-8 cases.
- `crates/heme-sed/tests/cli.rs`: pipes, permissions, links, failures, and plan/VM agreement over
  inputs larger than one block.
- Random scripts and inputs were compared with `bsed` during development.

## Performance

CPU time and peak memory with `benchmarks/run.py`, ten runs on a loaded Apple M-series Mac, 600,000 lines.

| Workload | `bsed` | `hsed` |
|---|---|---|
| `literal-global` | 13.5 ms, 4 MiB | 7.8 ms, 3 MiB |
| `regex-captures` (pivot byte) | 15.8 ms, 4 MiB | 16.2 ms, 3 MiB |
| `regex-captures-general` (Pike VM) | 919 ms, 5 MiB | 805 ms, 3 MiB |
| `filter` | 32.1 ms, 3 MiB | 21.0 ms, 3 MiB |
| `general-path` | 40.7 ms, 4 MiB | 27.0 ms, 3 MiB |

`regex-captures-general` and `filter` spend their time in the Pike VM of `heme-regex`, as Blood does.
Candidate for later work: at commit `8a8676a`, on `regex-automata`, hsed took 188 ms and 7.4 ms of CPU for
them (release build, same log and machine under load, least user plus system time of seven runs).
