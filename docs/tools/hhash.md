# hhash

Port of Blood `bhash` 0.1.0 (`apps/bhash`): BLAKE3 and SHA-256 checksums in the format of GNU `sha256sum`.

## How bhash works

- Files and pipes stream through a 256 KiB buffer. SHA-256 maps regular files of 512 KiB or more.
- BLAKE3 files of 2 MiB or more are cut into 256 KiB subtrees that workers read with `pread` and hash; the
  subtree values are merged in waves, so memory stays flat.
- With 32 or more regular files, or list entries, files are hashed in parallel and reported in order.
- `-c` keeps at most 1 MiB per line. Longer lines are malformed.

## How hhash works

- `heme-blake3` (see [heme-blake3.md](heme-blake3.md)) hashes 16 chunks at a time in eight lanes. The `sha2` crate
  uses the SHA instructions of the processor.
- `digest.rs`: a BLAKE3 file of 2 MiB or more is cut into tiles of 256 KiB. Up to 256 tiles at a time are shared
  equally among the workers, which read them with `pread`, and `Tree` merges their chaining values in order. If the
  file changes size, it is streamed instead. Nothing is mapped, so a file truncated during the run cannot raise
  `SIGBUS`.
- `check.rs` turns each block of a list into events, hashes the regular files among them in parallel when there are
  32 or more, then reports all events in list order. Hash mode does the same with windows of 1024 files.
- Pipes, devices and `/dev/fd` paths are never touched by workers: they are read in order, after the rows
  known so far have been written.
- `main` is the C entry point, so a closed stdout stays an error.

## Behavior worth knowing (same as bhash)

- `--completions=bash` prints the help page, and `--completions bash` is an error because `bash` is taken as a
  file. There is no completion script.
- A broken pipe ends hashing with 0, but a check runs to the end and keeps its exit code.
- A file literally named `-` is printed as `./-`.

## Differences

None known.

## Port map

| Blood | Heme | State | Reason |
|---|---|---|---|
| `std/hash.blood` (BLAKE3) | `heme-blake3` | same | |
| `std/crypto/sha256.blood` | `sha2` crate | replaced | Both use the SHA instructions. CPU time is within 3% on 256 MB |
| `hash.blood`: `Blake3Tree`, `try_blake3_par_fd`, `digest_raw_stream` | `digest.rs`: `Tree`, `blake3_parallel`, `stream` | same | |
| `hash.blood`: `try_sha256_mapped_fd` | `stream` | replaced | Reads 256 KiB at a time instead of mapping: 2 MB of memory instead of 258 MB, within 3% of the CPU time |
| `hash.blood`: `is_par_reg_file`, `digest_posix_reg_only` | `digest_if_regular`, `digest_many` | same | `rayon` is the worker pool |
| `main.blood`: `hash_all` | `main.rs`: `hash_all` | same | Windows of 1024 files instead of runs of regular files |
| `check.blood` | `check.rs` | same | A list block becomes a list of events first |
| `std/cli` | [`heme-cli`](heme-cli.md) | same | |

## Test map

Every ported test keeps the input and the checks of the original and is named after it.

| Blood test file | Tests | Rust files | Ported | Not ported |
|---|---|---|---|---|
| `apps/bhash/bhash_tests.blood` | 24 | `src/digest/bhash_tests.rs`, `src/check/bhash_tests.rs`, `src/args_tests.rs`, `tests/bhash_exec.rs` | 24 | 0 |

- The few checks of parsed options inside of two other tests are left out; what the options do is checked.
- Five tests look at both the inside and whole runs. Those parts are two Rust tests, because only an integration test
  can start the program: 29 Rust tests stand for the 24.
- Blood can pass on the value of a first tile that was already read. That does not happen here, so the checks with it
  are left out.
- The serial and parallel runs of the original are runs with one and with four `rayon` threads.
- Blood replaces the standard streams inside its process. `tests/bhash_exec.rs` runs the program with real ones: a
  closed pipe, a file whose offset shows how much was read, and `/dev/full`, which only Linux has.
- As in Blood, the part about names that are not UTF-8 runs on Linux only.

## Verification

- Conformance: `heme-conformance hhash`. bconform has no suite for bhash.
- `tests/process.rs`: closed stdout, early close, output before a blocking read, equal digests from a path, a
  redirect and a pipe, and the line length limit.
- 1,000 random runs (arguments and mutated checksum lists) gave the same output as `bhash`.
- Not checked: execution on Linux.
