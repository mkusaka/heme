# hfd

Port of Blood `bfd` 0.1.5 (`apps/bfd`, with `pkg/walk`, `pkg/regex` and `pkg/git/index`): a file finder with
the command line of fd 10.5.

## How bfd works

- Every directory is opened relative to its parent and listed once. Kinds come from `d_type`, and ignore files
  are noticed in that same listing, so a directory without them costs no probe.
- On macOS a search that filters on metadata (`-S`, `--changed-*`, `-t e`, `-t s|p|b|c`) lists with
  `getattrlistbulk(2)`, which returns sizes, times and modes in place of one `fstatat` per entry. Every other
  search uses `getdirentries64`. So does the streaming path behind `-I` and `-u`, which goes back to one
  `fstatat` per entry even when it filters on metadata.
- Cheap tests come first: kind, extension, pattern, then metadata.
- `-j 1` is a serial depth-first walk. Otherwise one thread scans up to 64 directories breadth-first, and only
  a tree that is still growing wakes the work-stealing workers (8 on macOS, up to 32 on Linux). Each worker
  formats into its own 64 KiB buffer and takes a lock only to write it.
- Ignore rules are indexed by literal name and by extension, with Bloom filters in front.
- Patterns stay as cheap as they can: SIMD substring search, specialized globs, and a DFA for regexes.
- `--tracked` reads `.git/index` (versions 2 to 4, SHA-1 and SHA-256) and walks nothing.

## How hfd works

hfd uses the ports of `pkg/walk` ([heme-walk](heme-walk.md)) and `pkg/regex` ([heme-regex](heme-regex.md)).
What is left is `apps/bfd` and the part of `pkg/git` that `--tracked` reads.

- `cli.rs`: a first pass over the raw bytes, then flag parsing with Blood's exact error text and suggestions.
- `serial.rs` is the engine of `-j 1`, `par_walk.rs` that of several threads and of `-L`. Both give a directory
  to `scan.rs`, which streams the kernel's records when no ignore rule can apply and collects them first when one
  can.
- `walk.rs` holds what the engines share: how flags become the settings of the walk, the kind and name filters,
  and the metadata a filter asks for.
- `pattern.rs` compiles a pattern to the cheapest matcher and, for `-p`, decides once per directory what its
  names still have to match.
- `git.rs` and `git/index.rs` find a repository and read its index. The paths of versions 2 and 3 stay in the
  bytes of the file.
- `main` is the C entry point, so a closed stdout stays an error.

## Batch system calls on macOS

Measured with a build of hfd that could force either listing, on 120,000 files in 6,000 directories (macOS
27 on ARM64, 10 cores, 15 runs each). The machine was heavily loaded, so only large differences mean anything.

| Search | Listing | Wall | System time |
| --- | --- | --- | --- |
| `-I -S +1500b` | `getattrlistbulk` | 307 ± 43 ms | 619 ms |
| `-I -S +1500b` | `getdirentries64` and `fstatat` | 416 ± 54 ms | 785 ms |
| `-I .` | `getattrlistbulk` | 330 ± 56 ms | 620 ms |
| `-I .` | `getdirentries64` | 286 ± 50 ms | 529 ms |

The bulk call saves about a fifth of the system time when metadata is needed and costs more when it is not.
hfd therefore uses it for exactly the metadata filters, including under `-I` and `-u`. `-o` still calls
`fstatat`, as in Blood, and `-t x` always asks `faccessat`. The plain listing also reads the end-of-directory
flag the kernel leaves in the buffer, which saves the last, empty read of every directory.

## Behavior worth knowing (same as bfd)

- `--color` highlights the matched text and ignores `LS_COLORS`.
- `-x` and `-X` run after the walk with an empty stdin. Output is printed in result order.
- `--help`, `-h` and `--completions bash` all print the same page.
- `-S1z` is a bare usage error, but `-S 1z` names the bad value.
- `-j1 -C DIR -p PATTERN` matches against the caller's directory, not `DIR`. Without `-j1` it uses `DIR`.
- `a++` is a possessive repeat, not the nested repeat fd reads.

## Differences

- `--self-update`, mentioned in upstream's changelog, does not exist in the pinned binary either.
- There is no Windows build.

## Port map

| Blood | Heme | State | Note |
| --- | --- | --- | --- |
| `main.blood` | `main.rs`, `cli.rs`, `usage.txt` | same behavior, other code | Blood derives its parser from a struct with `pkg/cli`. Heme reads one table of flags. |
| `pattern.blood` | `pattern.rs`, `pair.rs`, `fold.rs`, `glob.rs` | same matchers | `Compiled` has one variant for Blood's exact and folded forms, whose masks are 0. The rare pair of bytes comes from the `memchr` crate. |
| `walk.blood` | `walk.rs`, `paths.rs` | same | The filters of extensions and `-E`, the gate before a probe, and the probes. |
| `serial.blood` | `serial.rs`, `scan.rs` | same engine, one scan | see 1 |
| `par_walk.blood` | `par_walk.rs`, `scan.rs` | same engine, one scan | see 1 |
| `out.blood` | `out.rs` | same | see 2 |
| `exec.blood`, `format.blood` | `exec.rs` | same behavior | One template type serves `-x` and `--format`. |
| `size.blood`, `changed.blood`, `owner.blood` | `filter.rs` | same behavior | |
| `tracked.blood` | `tracked.rs` | same | |
| `pkg/git/index/format.blood`, `parse.blood` | `git/index.rs` | same checks, simpler loops | see 3 |
| `pkg/git/index/repo.blood`, `Repo` of `repo.blood` | `git.rs` | same | The repository's configuration, bare repositories, object names and the cache tree are left out, because `bfd` reads none of them. |

Where the code differs, and why:

1. Blood has a scan loop in each engine, and on macOS formats a batch of names from the generic cursor. Heme has
   one loop over the kernel's records for both engines and both systems, the way Blood does it on Linux.
   Metadata filters list with `getattrlistbulk` also under `-I` and `-u`, where Blood calls `fstatat` for each
   entry (see below). The last word of the buffer says that a directory has ended, which saves the empty read.
2. Blood reserves room for a batch and resumes it after a flush. `Batch::push` checks the room for each record.
3. Blood copies every path to one buffer and has a SIMD loop for each version. Heme leaves the paths of versions 2
   and 3 in the file and checks bytes one by one.

Instructions and peak memory, which depend little on the load of the machine (ARM64 macOS, `bfd` and `hfd` on the
workloads of `benchmarks/workloads/hfd.toml`, and `--tracked` on an index with 200,000 files):

| Workload | bfd | hfd | Difference |
| --- | --- | --- | --- |
| list-everything | 3,408 M, 6 MiB | 3,315 M, 4 MiB | 1, 2 |
| glob-with-ignore-rules | 2,915 M, 6 MiB | 2,814 M, 4 MiB | 1, 2 |
| regex | 3,408 M, 6 MiB | 3,308 M, 4 MiB | 1, 2 |
| size-filter | 4,861 M, 6 MiB | 3,690 M, 4 MiB | 1 |
| `--tracked`, version 2 | 510 M, 60 MiB | 321 M, 30 MiB | 3 |
| `--tracked`, version 4 | 470 M, 36 MiB | 240 M, 31 MiB | 3 |

## Test map

| Blood | Tests | Heme (`crates/heme-fd/src/tests`) | Ported | Not ported |
| --- | --- | --- | --- | --- |
| `apps/bfd/exec_tests.blood` | 4 | `exec.rs` | 4 | 0 |
| `apps/bfd/output_tests.blood` | 32 | `output.rs` | 32 | 0 |
| `apps/bfd/owner_tests.blood` | 5 | `owner.rs` | 5 | 0 |
| `apps/bfd/pattern_tests.blood` | 62 | `pattern.rs` | 61 | 1 |
| `apps/bfd/tracked_tests.blood` | 17 | `tracked.rs` | 17 | 0 |
| `apps/bfd/walk_tests.blood` | 73 | `walk.rs` | 72 | 1 |
| `pkg/git/index/index_tests.blood` | 47 | `git_index.rs` | 40 | 7 |
| `pkg/git/repo_tests.blood` | 12 | none | 0 | 12 |

Not ported:

- "win_open_path_bytes normalizes relative paths …" and "Windows bfd and RawWalk hide FILE_ATTRIBUTE_HIDDEN …" run
  only Windows code.
- "include_oids extracts …", the three tests of the `TREE` cache tree and "summary flags populate …" check fields
  that `git.status` and `git.diff` read. `bfd` does not, and Heme leaves them out.
- "resolve works on virtual MemFs …" and "resolve propagates stat I/O errors …" need Blood's file systems in memory
  and with injected faults. That a permission error does not find a repository further up is checked on disk.
- `repo_tests.blood` reads `core.fileMode` and `extensions.objectFormat` from a repository's configuration and opens
  bare repositories. `bfd` tells the object format from the index alone.
- The other tests of `pkg/git` (`git_tests`, `rev_tests`, `rev_parse_tests`) cover objects, references and
  revisions, which `bfd` does not use.

Ported without some of their checks:

- The assertions on Windows paths in "Windows -p normalizes …", "a Windows full-path glob …", "Windows path helpers …",
  "ignore_anchor_in rejects …", "fd 10.5.2: --ignore-file anchors …", "fd 10.5.2: hyperlink drops ./ …", "fast path
  filters …", "path helpers climb …" and "POSIX prefix preserves …", and the `PATHEXT` table in "-t x selects …".
- "raw-argv scanner derives …" compares the first pass with Heme's own table of flags.
- "FmtTemplate.parse and parse_word_bytes …": there is one parser, so the two ways to expand a path are compared.
- "filtered-out v2 and v4 entries …": the paths of version 2 have no buffer of their own.

A ported test runs a command line in the test process, with its output in memory and an empty environment. Where
Blood's test counts descriptors only on Linux, the ported one also does on macOS.

## Verification

- Unit and integration tests: 268, of which 231 are ported from Blood. The ported tests found one difference:
  after `-s -i --ignore-case=false`, the flag that is still on decides (now also a conformance case).
- Conformance: `heme-conformance hfd`, 402 cases over regular files. They sort their lines, because result
  order depends on the file system.
- `tests/suite.rs`: all 89 cases of upstream's `bconform` suite on its own corpus of links, a FIFO, modes and
  dated files, compared with `tests/suite.golden`, which was recorded from Blood. With `HEME_BLOOD_BIN` set the
  oracle is run again. `bconform` itself passes its 10 cases of `manifests/bfd.json`.
- `tests/cli.rs`: the cases of `manifests/bfd.json` (early close, closed and full stdout, SIGINT, terminal), and
  links, special files, permissions, trees deeper than `PATH_MAX` under a low descriptor limit, global ignores,
  raw bytes, and `--tracked` against `git ls-files`.
- Random comparison with Blood: 3,200 runs on random trees, ignore files and options, 2,000 regexes and about 250
  Unicode property names, 800 runs of `--tracked` on random repositories and 1,500 on corrupted indexes of every
  version and hash. One run differed and led to a fix: on a case-insensitive volume, a rule above the root sees
  the root in the case it was written in.
- Not checked: execution on Linux (it compiles and passes clippy there), names that are not UTF-8 (APFS refuses
  them, so those tests only run elsewhere), and `/dev/full`.

## Preliminary benchmark

CPU time of 24 alternating runs each on 60,000 files in 3,000 directories, on a machine with a load average above
100. These times are not for publication; the port map has the instructions and the memory.

| Arguments | bfd, user and system | hfd, user and system |
| --- | --- | --- |
| `.` | 11 ms, 296 ms | 8 ms, 291 ms |
| `file_[0-9]+\.rs$` | 12 ms, 307 ms | 10 ms, 300 ms |
| `-g *.rs` | 9 ms, 313 ms | 7 ms, 308 ms |
| `-I -S +1b ''` | 18 ms, 450 ms | 10 ms, 318 ms |

The wall times of `benchmarks/run.py hfd` (10 runs) were 256 to 302 ms for hfd, 229 to 299 ms for bfd and 256 to
326 ms for fd, with standard deviations of 20 to 40 ms.
