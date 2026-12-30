# hhash

Port of Blood `bhash` 0.1.0 (`apps/bhash`): BLAKE3 and SHA-256 checksums in the format of GNU `sha256sum`.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How bhash works

- Files and pipes stream through a 256 KiB buffer. SHA-256 maps regular files of 512 KiB or more.
- BLAKE3 files of 2 MiB or more are cut into 256 KiB subtrees that workers read with `pread` and hash; the
  subtree values are merged in waves, so memory stays flat.
- With 32 or more regular files, or list entries, files are hashed in parallel and reported in order.
- `-c` keeps at most 1 MiB per line. Longer lines are malformed.

## Behavior worth knowing (same as bhash)

- `--completions=bash` prints the help page, and `--completions bash` is an error because `bash` is taken as a
  file. There is no completion script.
- A broken pipe ends hashing with 0, but a check runs to the end and keeps its exit code.
- A file literally named `-` is printed as `./-`.
- In `hhash FILE -`, the row of `FILE` comes out only after standard input has ended. The hand-written port that this version replaces wrote it at once (`rows_come_out_after_an_input_that_is_still_open` in `tests/process.rs`).

## Differences

- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/bhash/check.blood` | `check.rs` |
| `apps/bhash/hash.blood` | `hash.rs` |
| `apps/bhash/main.blood` | `main.rs`, `expanded/main.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

BLAKE3 (`std/hash.blood`) is not translated. [`heme-blake3`](heme-blake3.md) stands for it: a port of the same tree and the same kernels, whose digests are compared with the reference vectors and with `bhash`.

SHA-256 (`std/crypto/sha256.blood`) is translated. Its rounds use the SHA instructions of the processor.

## Hand edits

None.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bhash/bhash_tests.blood` | 24 | `tests/bhash.rs` | 24 |
| Total | 24 | | 24 |

`tests/process.rs` starts the program itself and is not from Blood.

## Earlier verification (Blood v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all of the test map pass.
- Conformance: `heme-conformance --live hhash`, 109 cases, compared with the Blood binary that runs beside it. No difference.
- 24,000 random runs (arguments and damaged checksum lists) gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 22 combinations of options and inputs, many of them with text that is not ASCII:
0.96 times the instructions and 0.85 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 0.99.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 3 workloads of `benchmarks/workloads/hhash.toml`: 0.87 to 1.00 times that of Blood.
