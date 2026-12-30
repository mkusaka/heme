# hloc

Port of `blood-loc` 0.1.0 (`apps/blood-loc`, `pkg/walk`): files, lines, code, comments and blanks for 39
languages.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How blood-loc works

- Workers take directories from a channel, list them (`getattrlistbulk` on macOS), apply the ignore rules and
  count the files with `openat`, reusing one 256 KiB buffer each.
- The scanner streams 256 KiB chunks. Vector paths classify 64 bytes at a time for plain text, code, block
  comments, markup and YAML; the rest is a state machine. JavaScript and TypeScript keep a scope stack to tell
  a regular expression from a division.
- Ignore rules are indexed by exact name and extension, with Bloom filters in front.

## Behavior worth knowing (same as blood-loc)

- Git's ignore files apply outside repositories too. Rules above the walked root apply up to its repository,
  but `/` itself is never read.
- Symbolic links are followed on the command line and nowhere else.
- A path given twice is counted twice.
- Comment detection is lexical: heredocs, shell `case` patterns and similar constructs are not understood.

## Differences

- Shell completion functions are called `_hloc_complete`. The runner rewrites the name before comparing.
- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/blood-loc/lang.blood` | `lang.rs`, `expanded/lang.rs` |
| `apps/blood-loc/main.blood` | `main.rs`, `expanded/main.rs` |
| `apps/blood-loc/report.blood` | `report.rs` |
| `apps/blood-loc/scan.blood` | `scan.rs` |
| `apps/blood-loc/workers.blood` | `workers.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

The walk of directories is [`heme-walk`](heme-walk.md), translated from `pkg/walk`.

## Hand edits

| Where | Edit | Reason |
|---|---|---|
| `main.rs`: the first line of the help | "fast pure-Blood code line counter" is "fast code line counter" | The program is written in Rust |

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/blood-loc/loc_tests.blood` | 56 | `tests/loc.rs` | 56 |
| Total | 56 | | 56 |

`tests/process.rs` starts the program itself and is not from Blood.

## Earlier verification (Blood v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all of the test map pass.
- Conformance: `heme-conformance --live hloc`, 134 cases, compared with the Blood binary that runs beside it. No difference.
- 4,560,000 random files gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 40 combinations of options and inputs, many of them with text that is not ASCII:
0.95 times the instructions and 0.84 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 0.89.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 2 workloads of `benchmarks/workloads/hloc.toml`: 1.01 to 1.01 times that of Blood.
