# hmd

Port of Blood's `bmd` 0.1.0 (`apps/bmd`, with `pkg/md`, the escape scanner of `pkg/ansi`, and the entity table of
`pkg/html`) at the pinned commit, translated by `blood2rs`: renders Markdown as ANSI for a terminal or as HTML. Only
`Cargo.toml`, the heads of the crates (`src/lib.rs`, `src/root.rs`), `src/bin.rs`, and `growth.rs` are written by hand. Each
file of Blood is the Rust file of the same name.

## Features

- Flavors: document (default), `--commonmark` (0.31.2) and `--gfm`. Output: `--ansi` (default for the document flavor) or
  `--html` (default for the other two). The last flag of each pair wins.
- `--width N` wraps ANSI output, `--unsafe-html` trusts raw HTML and, in CommonMark and GFM, any URL scheme. `-V`, `-h`,
  `--help`, `--help-all` and `--completions bash|zsh|fish`.
- Reads one file or stdin (`-` or nothing; `-- -` is a file named `-`). Paths may be non-UTF-8.
- Exit 0 on success and on a closed output pipe; 2 for usage errors, I/O errors and input that is not UTF-8. Output of
  earlier reads stays on stdout when a later read fails.

## Blood's design

- **Streaming.** Complete top-level blocks are written after each 64 KiB read. A block that may use a reference defined later
  is held, along with everything after it. Once 64 KiB are held, the rest of the input is read once for definitions only and
  then replayed: from the same descriptor for a regular file, from a scratch file for a pipe.
- **Linear time.** Nesting uses explicit stacks without a depth limit. Failed searches (code spans, comments, thematic
  breaks, link destinations) are remembered or bounded. ANSI prefixes stop at 32 levels, and padding of ragged table rows is
  capped.
- **Memory.** Bounded by the largest top-level block, the definitions and the heading slugs. A table or paragraph as large as
  the input is held in full.
- **Speed.** Plain paragraphs, headings, fence bodies and table rows are written straight from the input and skip the event
  queue. Byte classes are tested with nibble tables. There is no parallelism.

## Safety

- Raw HTML is escaped unless `--unsafe-html` is given; GFM filters its nine tags even then.
- Without trust only relative URLs, fragments, `http`, `https` and `mailto` become links. The check runs on the decoded target
  and ignores control characters inside the scheme. A refused link leaves its text, a refused image its description.
- ANSI output drops escape sequences, C0 (except tab), DEL, C1, line and paragraph separators and bidi controls of the input
  before adding its own SGR codes.

## Differences

- The bash and zsh completion functions are named `_hmd_complete`, and usage and version text say `hmd`.
- The temporary directory for input that is replayed from a pipe is `.hmd.heme-tmp-PID-N`, where Blood has `.bmd.blood-tmp-PID-N`.
  See the names of temporary files in `heme-rt.md`.
- Of `pkg/html` only `entity.blood` is here. The rest covers templates, attributes, CSS and URL types that `bmd` does not use.
- Limits on steps (`@budget(max_steps: n)`, five in `pkg/md`) count the steps of Blood's interpreter. The Rust tests count
  instructions of the processor instead, one for each step, which only macOS reports to a process without privileges. On
  other systems the tests in `growth.rs` check what the limits stand for: four times the input takes less than six times the
  CPU time.
- When the path names a standard output that was closed at the start, the text of the error differs: `hmd /dev/fd/1 >&-` and
  `hmd /dev/stdout >&-` say "Is a directory" where Blood says "Bad file descriptor" (macOS). Both exit with 2. See "Closed standard streams" in
  `heme-rt.md`. Without such a path, closed streams give the same text and exit code as in Blood.
- Windows is not supported.

Changed from the first version, which was written by hand:

- The temporary directory was named `hmd-..`. Its name now has the form of Blood's, see above. Only the message about a missing `TMPDIR`
  shows it.
- On Linux, the test for closed streams expected "Bad file descriptor" for `hmd /dev/stdin <&-`. Blood says "No such file or directory"
  there, and so does the test now.

Quirks kept from Blood: footnotes are not implemented, heading ids drop non-ASCII characters, and an image whose whole label is
another image collapses into one image.

## Test map

| Blood | Rust | Tests, all ported | Not ported |
| --- | --- | --- | --- |
| `pkg/md/block_tests.blood` | `tests/block.rs` | 15 | 0 |
| `pkg/md/gfm_tests.blood` | `tests/gfm.rs` | 12 | 0 |
| `pkg/md/inline_tests.blood` | `tests/inline.rs` | 15 | 0 |
| `pkg/md/md_tests.blood` | `tests/md.rs` | 26 | 0 |
| `pkg/md/raw_tests.blood` | `tests/raw.rs` | 8 | 0 |
| `pkg/md/reference_tests.blood` | `tests/reference.rs` | 14 | 0 |
| `pkg/md/render_ansi_tests.blood` | `tests/render_ansi.rs` | 21 | 0 |
| `pkg/ansi/scan_tests.blood` | `tests/scan.rs` | 19 | 0 |
| `apps/bmd/bmd_tests.blood` | `tests/bmd.rs` | 20 | 0 |
| `pkg/html/entity_tests.blood` | `tests/entity.rs` | 8 | 0 |

`growth.rs` is an addition: the inputs of the tests with a limit on steps at two sizes. So is `crates/heme-md/tests/cli.rs`, which runs the
program: pipes, boundaries of reads, the replay, closed streams, deep nesting, and random documents whose output must have no tag, no
script URL, and no escape sequence but those of the renderer. It has 11 tests, and one more on Linux. Ten of the eleven pass with Blood's own
program as well; the other one asks for the name of the temporary directory.

## Checks

On Linux x86-64, Linux ARM64, and macOS ARM64, on the machines of GitHub, unless something else is said:

- Upstream tests: `pkg/ansi` 19 of 19, `pkg/html/entity` 8 of 8, `pkg/md` 111 of 111, `apps/bmd` 20 of 20. On macOS ARM64 also
  with the seeds 0 to 7 of the standard library. Every limit on allocations (64) and on steps (5) has a check.
- Conformance: 345 of 345 cases against the pinned binary.
- 398 combinations of input and flags on documents of up to 6 MB, 2.1 GB of output: standard output, standard error, and exit code are
  those of Blood. 72 of them read text that is nearly all outside of ASCII, or broken UTF-8.
- 90,000 random documents with three sets of flags each, half of them through a pipe (seeds 7001 to 7005; 40,000 on each Linux, 10,000
  on macOS): no difference in 270,000 runs.
- What the converter leaves out: `reads.py` names nothing without a reason. Numbers whose type Rust chose by itself: `numfb.py` names one,
  the count of a shift.
- Vector operations: all that the crates and the functions of std they call use are compared with Blood on macOS ARM64.

A document from a pipe can arrive in parts. If a later part is not UTF-8, what came before it is written if a read ended there, so both
programs write more or less of it from one run to the next. The comparison accepts that one output begins with the other, if both stop
with the same message, and then compares the same document as a file.

## Performance

Instructions against Blood in the 398 combinations above, one run each (macOS ARM64; `opt-level = 3`, `lto = "fat"`, one codegen unit,
`panic = "abort"`, checks for overflow in the translated crates): median 0.90, lowest 0.79, highest 1.07 (`table-wide:w200`). Peak memory is at most 1.02 times Blood's.

The start of the program costs no more: `--version` takes 14.9 million instructions against 15.2 million (medians of 41 runs).

CPU time was taken on a busy machine and is not stated.
