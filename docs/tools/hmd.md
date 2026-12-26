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

| Module | Role |
|---|---|
| `stream` | splits lines (LF, CR, CRLF), decides when blocks can be written, indexing and replay |
| `blocks` | container stack, leaf blocks, pipe tables; emits events over a normalized text buffer |
| `inline` | one lexical pass to tokens, then emphasis resolution with per-class opener stacks |
| `reference`, `autolink`, `raw`, `entity`, `url` | grammar of links, autolinks, HTML, references and the URL policy |
| `html`, `ansi` | renderers over the same events and tokens |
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
- **Speed.** Plain paragraphs and headings skip the event queue. Byte classes are tested in 32-byte
  blocks written so that the compiler vectorizes them; there is no target-specific code. The
  only `unsafe` is the startup check in `src/startup.rs`. There is no parallelism, as in Blood.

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

## Verification

- `conformance/cases/hmd.toml` covers each CommonMark and GFM section in several flavors, escaping,
  the URL policy, encodings, wrapping, tables and the command line.
- `tests/cli.rs` covers pipes, read boundaries, replay, scratch files, closed descriptors, deep
  nesting and output safety properties.
- Compared with the pinned binary outside the repository, without a mismatch: over 100,000 random
  documents in eleven flag combinations (most of them in batches), 95 inputs of 64 to 300 KB, some
  with late definitions or malformed bytes, as file, redirect and pipe, 5,000 random
  command lines, and all 3,210 string literals of Blood's Markdown tests in three modes each. Every scalar from U+00A0 was compared for width and
  for emphasis flanking, every one below U+20000 for label folding, and every named reference.
- Not verified: the CommonMark specification's own JSON examples (the cases follow its sections
  instead), and any run on Linux beyond `cargo check`.
