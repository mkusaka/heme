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

- `cli.rs`: a first pass over the raw bytes, then flag parsing with Blood's exact error text and suggestions.
- `sys.rs`: the listing backends. `getdents64` on Linux; `__getdirentries64` or `getattrlistbulk` on macOS;
  `readdir` elsewhere. File names that fail the name filters are never copied out of the kernel's buffer.
- `walk.rs`: one directory scan shared by the serial walk, the breadth-first start and the worker pool. Busy
  workers keep a private stack and give half of it away only when someone is idle. Parents stay open for
  `openat` within a budget taken from `RLIMIT_NOFILE`; past it, directories are reopened by path.
- `ignore.rs`: each directory that brings rules adds one immutable level, linked to the level above it. Blood
  copies the inherited rules instead.
- `regex.rs`: a port of Blood's parser, because which patterns are refused, and with which byte range, is
  visible behavior. The result is lowered to `regex-automata`. A small thread-list matcher covers possessive
  repeats and the leftmost-longest spans that `--color` highlights.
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

- Blood refuses a regex whose DFA grows past an internal state limit. hfd runs it. The limits on pattern
  length, nodes, groups, atoms and character classes are the same.
- `--self-update`, mentioned in upstream's changelog, does not exist in the pinned binary either.

## Verification

- Conformance: `heme-conformance hfd`, 394 cases over regular files. They sort their lines, because result
  order depends on the file system.
- `tests/suite.rs`: all 89 cases of upstream's `bconform` suite on its own corpus of links, a FIFO, modes and
  dated files, compared with `tests/suite.golden`, which was recorded from Blood. With `HEME_BLOOD_BIN` set the
  oracle is run again.
- `tests/cli.rs`: the cases of `manifests/bfd.json` (early close, closed and full stdout, SIGINT, terminal), and
  links, special files, permissions, trees deeper than `PATH_MAX` under a low descriptor limit, global ignores,
  raw bytes, and `--tracked` against `git ls-files`.
- Random comparison with Blood: 4,600 runs on random trees, ignore files and options, 9,000 regexes, 900
  generated or corrupted Git indexes, and about 250 Unicode property names. The only differences were the
  order of results from several threads.
- Not checked: execution on Linux (it compiles and passes clippy there), names that are not UTF-8 (APFS refuses
  them, so that test only runs elsewhere), and `/dev/full`.

## Preliminary benchmark

`benchmarks/run.py hfd`, 8 runs, on a machine with a load average above 300. These numbers are not for
publication.

| Workload | fd | bfd | hfd |
| --- | --- | --- | --- |
| list-everything | 412 ms | 266 ms | 301 ms |
| glob-with-ignore-rules | 253 ms | 244 ms | 281 ms |
| regex | 316 ms | 283 ms | 286 ms |
| size-filter | 463 ms | 370 ms | 332 ms |

The gaps between bfd and hfd are within one standard deviation (32 to 59 ms). Peak memory was 4 to 5 MiB for
hfd, 5 to 6 MiB for bfd and 11 to 13 MiB for fd.
