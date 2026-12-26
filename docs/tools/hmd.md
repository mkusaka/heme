# hmd

Port of Blood's `bmd` 0.1.0 (`apps/bmd`, `pkg/md`, and the escape scanner of `pkg/ansi`): renders
Markdown as ANSI for a terminal or as HTML.

## Features

- Flavors: document (default), `--commonmark` (0.31.2) and `--gfm`. Output: `--ansi` (default for
  the document flavor) or `--html` (default for the other two). The last flag of each pair wins.
- `--width N` wraps ANSI output, `--unsafe-html` trusts raw HTML and, in CommonMark and GFM, any
  URL scheme. `-V`, `-h`, `--help`, `--help-all` and `--completions bash|zsh|fish`.
- Reads one file or stdin (`-` or nothing; `-- -` is a file named `-`). Paths may be non-UTF-8.
- Exit 0 on success and on a closed output pipe; 2 for usage errors, I/O errors and input that is
  not UTF-8. Output of earlier reads stays on stdout when a later read fails.
- A standard descriptor that is closed at startup is an error once it is used (`src/startup.rs`
  records it, because the Rust runtime reopens it on `/dev/null`).

## Design

The crate is a library, `heme_md` (Blood's `pkg/md`), and the binary `hmd` (`apps/bmd`).

| Module | Role |
|---|---|
| `app`, `cli`, `sys`, `startup` | the binary: streaming and replay, command line, replaceable OS calls, closed descriptors |
| `stream` | splits lines (LF, CR, CRLF), decides when blocks can be written, indexing and replay |
| `blocks`, `events` | container stack, leaf blocks, pipe tables; the public event stream with source offsets |
| `inline` | one lexical pass to 24-byte tokens, then emphasis resolution with per-class opener stacks |
| `reference`, `autolink`, `raw`, `entity`, `url` | grammar of links, autolinks, HTML, references and the URL policy |
| `html`, `ansi` | renderers over the same events and tokens |
| `simd`, `bytes`, `stage` | byte sets, searches, UTF-8 validation, byte scans, the stack buffer for small output pieces |
| `ctl`, `unicode`, `tables` | escape sequence scanner, grapheme clusters and widths, generated tables |

- **Streaming.** Complete top-level blocks are written after each 64 KiB read. A block that may use
  a reference defined later is held, along with everything after it. Once 64 KiB are held, the rest
  of the input is read once for definitions only and then replayed: from the same descriptor for a
  regular file, from a scratch file for a pipe.
- **Linear time.** Nesting uses explicit stacks without a depth limit. Failed searches (code spans,
  comments, thematic breaks, link destinations) are remembered or bounded. ANSI prefixes stop at 32
  levels, and padding of ragged table rows is capped.
- **Memory.** Bounded by the largest top-level block, the definitions and the heading slugs. A
  table or paragraph as large as the input is held in full.
- **Speed.** Plain paragraphs, headings, fence bodies and table rows are written straight from the
  input and skip the event queue. Byte classes are tested with nibble tables on NEON and SSSE3,
  with compares on baseline x86-64, and with arrays elsewhere. There is no parallelism, as in
  Blood.
- **Unsafe.** The startup check (`startup`). Vectors are in `heme-simd`.

## Safety

- Raw HTML is escaped unless `--unsafe-html` is given; GFM filters its nine tags even then.
- Without trust only relative URLs, fragments, `http`, `https` and `mailto` become links. The check
  runs on the decoded target and ignores control characters inside the scheme. A refused link
  leaves its text, a refused image its description.
- ANSI output drops escape sequences, C0 (except tab), DEL, C1, line and paragraph separators and
  bidi controls of the input before adding its own SGR codes.

## Differences from Blood

- The bash and zsh completion functions are named `_hmd_complete`, and usage and version text say
  `hmd`.
- The scratch file for pipes is unlinked right after it is opened, so a killed process leaves
  nothing behind. Its random path, seen only in error messages, starts with `hmd-`.
- The amount of held output that triggers a replay counts Rust's structure sizes. The rendered text
  is the same; for malformed input the amount written before the error could differ in theory.
- Windows is not supported.

Quirks kept from Blood: footnotes are not implemented, heading ids drop
non-ASCII characters, and an image whose whole label is another image collapses into one image.

## Port map

Blood files are under `apps/bmd`, `pkg/md`, `pkg/ansi`, `pkg/html` and `std`; Heme files are under
`crates/heme-md/src`. "Same" means the same algorithm, fast paths, buffer reuse and data layout.

| Blood | Heme | State | Notes |
|---|---|---|---|
| `bmd/main.blood` | `app.rs`, `cli.rs`, `sys.rs`, `main.rs` | same | 64 KiB chunks, split scalar held back, index and replay with `read_at`, no second UTF-8 check of the private scratch file. The scratch file is unlinked once open instead of at exit. |
| `bmd` on Windows (VT mode) | - | missing | Windows is not a target. |
| `md/md.blood` | `lib.rs`, `stream.rs`, `events.rs` | same | Options, one-shot functions, `Batch` and `parse_events`. |
| `md/stream.blood` | `stream.rs` | same | Line feed mask iterator, direct paragraphs and headings, bulk fence copy, bookmarks, `EventStream`, scratch buffers dropped above the same capacity. |
| `md/block.blood`, `md/scan.blood` | `blocks.rs`, `bytes.rs` | same | Container path, thematic break memo, source runs, 32-byte row splitter with the same fallback, plain line shortcut. |
| `md/inline.blood` | `inline.rs`, `bytes.rs` | same | Special byte mask cursor, 24-byte tokens, delimiter runs, pending opener shortcut, bounded searches. |
| `md/flank.blood` | `unicode.rs` | same | Common letter ranges first, then the symbol table. |
| `md/autolink.blood` | `autolink.rs`, `bytes.rs` | same | Vector probe for `@`, `ww`, `://`; 16-byte candidates. |
| `md/raw.blood` | `raw.rs` | same | Failed searches are remembered. |
| `md/reference.blood` | `reference.rs`, `url.rs` | same | ASCII label check, 128-byte stack label, verbatim URL flag. |
| `md/entity.blood`, `html/entity.blood` | `entity.rs`, `tables.rs` | same | The packed 4096-slot hash table. Only `named_entity_into` is used by `md`; whole-string decoding is not carried. |
| `md/render_html.blood` | `html.rs`, `stage.rs` | same | 256-byte stack buffer, escape frontier, one-tag inline sentinels, plain table rows, heading ids. |
| `md/render_ansi.blood` | `ansi.rs`, `stage.rs` | same | Vector wrapping of ASCII, scalar and cluster wrapping behind it, column shrinking, prefix cap of 32. |
| `ansi/scan.blood` | `ctl.rs` | same | Control scan, sequence end, resumable stripping, kept link pairs. The parts only `bat` uses are in its crate. |
| `std.simd` | [`heme-simd`](heme-simd.md), `simd.rs` | same | Baseline x86-64 has no byte shuffle, so a set is tested by compares. |
| `std.bytes.find_byte*`, `find` | `memchr` crate | replaced | Same results; picks AVX2 at run time on x86-64. |
| `std.bytes` UTF-8 validation | `simd::is_utf8` | same | Vector validation. `str::from_utf8` handles short tails and baseline x86-64. |
| `std.Map` for heading ids | `slugs.rs` | same | Entries in insertion order beside a `hashbrown` table of 32-bit positions, with the hashes kept, so growing rebuilds only the table. The slugs are packed in one buffer, and the hash is randomly keyed. |
| `std.Map` elsewhere | `std::collections::HashMap` | replaced | Swiss table with a randomly keyed hash, for references and backtick runs. |
| `std.unicode` graphemes, width, folding | `unicode.rs`, `tables.rs` | same | Tables generated from Blood's data. |
| `std.cli` | `cli.rs` | replaced | Only the flags of `bmd`, with the same diagnostics. |

The replacements were judged by whole runs, not in isolation: the documents that lean on them (long
lines, fences, headings with ids) stay within 2% of Blood or below it.

## Performance

CPU is user plus system time and memory is peak RSS: medians of ten `benchmarks/run.py` runs on
an ARM64 Mac under load. "Before" is the first version of this port.

| Workload | Blood | Before | Now | Now / Blood | Instructions, Blood / now |
|---|---|---|---|---|---|
| mixed-gfm-html | 40.5 ms, 2.9 MiB | 52.9 ms, 2.4 MiB | 36.9 ms, 2.3 MiB | 0.91x CPU, 0.79x RSS | 603M / 552M |
| mixed-ansi | 56.2 ms, 2.7 MiB | 71.2 ms, 2.5 MiB | 53.7 ms, 2.4 MiB | 0.95x CPU, 0.90x RSS | 786M / 773M |
| prose-html | 6.8 ms, 2.6 MiB | 12.0 ms, 2.1 MiB | 6.4 ms, 2.1 MiB | 0.94x CPU, 0.82x RSS | 75M / 68M |
| late-definition-html | 47.4 ms, 3.7 MiB | 59.9 ms, 3.2 MiB | 44.4 ms, 3.0 MiB | 0.94x CPU, 0.82x RSS | 702M / 642M |

`distinct-headings-html-rss` (200,000 different headings) was added later. Its peak was 22 MiB while
a `HashMap` with owned keys held the heading ids, because growing it kept two full tables at once.
With the layout of `std.Map` it is 15 MiB, against 16 MiB for Blood, at 1660M instructions against
1757M and equal CPU time.

## Test map

Every upstream test is one Rust test with the same input and checks, named after the original.
`tests/kit.rs` maps Blood's names to the crate.

| Blood test file | Tests | Rust file (`src/`) | Ported | Not ported |
|---|---|---|---|---|
| `apps/bmd/bmd_tests.blood` | 20 | `bmd_tests.rs` | 20 | 0 |
| `pkg/md/block_tests.blood` | 15 | `tests/block.rs` | 15 | 0 |
| `pkg/md/gfm_tests.blood` | 12 | `tests/gfm.rs` | 12 | 0 |
| `pkg/md/inline_tests.blood` | 15 | `tests/inline.rs` | 15 | 0 |
| `pkg/md/md_tests.blood` | 26 | `tests/md.rs` | 26 | 0 |
| `pkg/md/raw_tests.blood` | 8 | `tests/raw.rs` | 8 | 0 |
| `pkg/md/reference_tests.blood` | 14 | `tests/reference.rs` | 14 | 0 |
| `pkg/md/render_ansi_tests.blood` | 21 | `tests/render_ansi.rs` | 21 | 0 |
| `pkg/ansi/scan_tests.blood` | 19 | `tests/scan.rs` | 19 | 0 |
| `pkg/html/entity_tests.blood` | 8 | `tests/entity.rs` | 2 | 6 |

- The six entity tests exercise `decode_entities*` only, which decodes whole strings and names
  without a semicolon. `md` never calls it, so there is no code to test. Of the second ported test,
  the count of names without a semicolon is left out for the same reason.
- The other 130 tests of `pkg/html` cover templates, attributes, CSS and URL types that `bmd` does
  not use.
- Blood's step budgets become CPU time limits (40 ns a step), its allocation budgets a counting
  allocator, and its fresh random seeds 64 fixed ones. Its in-memory and fault-injecting file
  systems are the `sys::Fs` implementations in `bmd_tests.rs`.
- The test about file names that are not UTF-8 runs only on Linux, as in Blood.
- Other tests (`tests/cli.rs` and the `tests` modules inside the source files) are additions: real
  processes, pipes and closed descriptors, and vector code against byte loops.

## Verification

- `conformance/cases/hmd.toml` covers each CommonMark and GFM section in several flavors, escaping,
  the URL policy, encodings, wrapping, tables and the command line.
- Blood's own tests: see the test map. `tests/cli.rs` adds pipes, read boundaries, replay, scratch
  files, closed descriptors, deep nesting and output safety properties.
- Compared with the pinned binary outside the repository, without a mismatch: 66,000 random
  documents in batches over eleven flag combinations, 95 inputs of 64 to 300 KB, some with late
  definitions or malformed bytes, as file, redirect and pipe, 5,000 random command lines, and all
  3,210 string literals of Blood's Markdown tests in three modes each. Every scalar from U+00A0 was
  compared for width and for emphasis flanking, every one below U+20000 for label folding, and
  every named reference.
- Not verified: the CommonMark specification's own JSON examples (the cases follow its sections
  instead), and any run on Linux or x86-64 beyond `cargo clippy`.
