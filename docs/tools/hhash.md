# hhash

Port of Blood `bhash` 0.1.0 (`apps/bhash`): BLAKE3 and SHA-256 checksums in the format of GNU `sha256sum`.

## How bhash works

- Files and pipes stream through a 256 KiB buffer. SHA-256 maps regular files of 512 KiB or more.
- BLAKE3 files of 2 MiB or more are cut into 256 KiB subtrees that workers read with `pread` and hash; the
  subtree values are merged in waves, so memory stays flat.
- With 32 or more regular files, or list entries, files are hashed in parallel and reported in order.
- `-c` keeps at most 1 MiB per line. Longer lines are malformed.

## How hhash works

- The `blake3` and `sha2` crates provide the compression functions, both with CPU detection.
- `digest.rs`: a recursive split along the BLAKE3 tree (`blake3::hazmat`, `rayon::join`) reads each 256 KiB
  leaf with `pread`. If the file changes size, it is streamed from the start instead. Nothing is mapped, so a
  file truncated during the run cannot raise `SIGBUS`.
- `check.rs` turns each block of a list into events, hashes the regular files among them in parallel, then
  reports all events in list order. Hash mode does the same with windows of 1024 files.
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

## Verification

- Conformance: `heme-conformance hhash`. bconform has no suite for bhash.
- `tests/process.rs`: closed stdout, early close, output before a blocking read, equal digests from a path, a
  redirect and a pipe, and the line length limit.
- 1,000 random runs (arguments and mutated checksum lists) gave the same output as `bhash`.
- Not checked: execution on Linux.
