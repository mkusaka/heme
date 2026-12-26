# hsd

Port of `blood-sd` (`apps/blood-sd`, which uses `pkg/regex`). The reference is Blood v0.0.23.

## Blood's design

- FIND is matched against about ten special shapes (literal, case-insensitive literal, `^lit$`, one
  class, `(class)sep(class)`, ...), each with its own SIMD search. Other patterns use a flat DFA to
  find spans and a Pike VM for captures.
- Standard input and files over 256 KiB are processed in blocks of whole lines when the pattern
  cannot look across a newline. Otherwise the whole input is read.
- A file is edited through a sibling temporary: write, `fchmod` to the original's permission bits,
  sync, rename, sync the directory. A file without a match is not touched.
- Symlinks and special files are refused, except in a preview. Single threaded.

## Port

| File | Role |
|---|---|
| `cli.rs` | Arguments, with Blood's clap-style messages |
| `pattern.rs` | Parser for Blood's regex dialect, including its messages and byte ranges |
| `matcher.rs` | Literal, `class+`, `class+ c class+`, `regex-automata`, or the Pike VM |
| `pike.rs` | Pike VM for `(?!X)` and possessive repeats |
| `replace.rs` | Escapes, `$` templates, match iteration |
| `preview.rs` | Unified diff and JSON |
| `entry.rs` | C entry point that keeps closed standard streams unusable |
| `main.rs` | Streaming and atomic file edits |

- The dialect is close to Rust's `regex`, but refusals are part of the interface (they print a byte
  range), so the parser is a port rather than a translation to `regex` syntax. Unicode tables come
  from `regex-syntax`.
- Blood uses its DFA, which prefers the longest match, for patterns without alternation, lazy
  repeats or line anchors when the replacement needs no groups. `a?(ab)?` therefore matches `ab` as
  a whole. The port follows the same rule.
- Files and standard input share one loop. A file is scanned first, and the temporary is only
  created at the first match, starting with a copy of the text before it. Memory stays at one block
  plus the longest line.
- Before the rename, the path must still be the inode that was opened. Blood checks this for files
  over 256 KiB only.

## Behaviour kept from Blood

- `$` and empty patterns also match after the final newline.
- One invalid backslash escape in REPLACE leaves all backslashes in it literal.
- `--json` counts the replacements of a file even when it could not be written.
- Setuid bits are dropped and hard links are broken by an edit.

## Differences

- Blood refuses some patterns because its compile-time DFA budget runs out, such as `.*a.{20}`. hsd
  accepts them.
- After a top-level `(?-u)`, Blood also finds empty matches between the bytes of one character.
  hsd steps over whole characters.
- FIND over 4096 bytes is accepted when it is a case-sensitive literal. Blood also accepts it for
  case-insensitive and `^`/`$`-anchored literals.
- The temporary is called `.NAME.heme-tmp-PID-N`.
- After one file failed, Blood stops a following `-` after its first block and drops the rest. hsd
  rewrites the whole stream. Both exit with status 2.

## Checks

- `conformance/cases/hsd.toml`: 476 cases for the command line, dialect, templates, flags, bytes,
  edges, file edits and previews. The two known differences above are recorded as divergences.
- `crates/heme-sd/tests/cli.rs`: permissions, links, special files, failed writes, long names,
  pipes, and agreement between streamed, in-place and single-block results.
- Random patterns, templates and inputs were compared with `blood-sd` during development.
