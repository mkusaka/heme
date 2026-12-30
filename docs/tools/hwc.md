# hwc

Port of `bwc` 0.1.0 from Blood v0.0.28 (`apps/bwc`): newline, word, character, byte and display-width counts.

The code is translated file by file with `blood2rs`: every function, type and constant has the name it has in Blood, in the case that Rust uses, and the comments come from Blood.

## How bwc works

- One pass over 256 KiB reads with 64-byte vector blocks; invalid UTF-8 falls back to a scalar walker.
- `-c` on a regular file, and `-m` in the single-byte locale, answer from `fstat`. A seekable stdin is
  moved to its end.
- Regular files and seekable native stdin with at least 8 MiB remaining use up to eight workers.
  They claim 4 MiB tiles dynamically (2 MiB floor, 4096 tiles at most) and reuse 512 KiB `pread`
  buffers. Additive counts reduce directly; words and display widths merge UTF-8-aligned segments
  in order, including tab stops across tiles. A short read, error or size mismatch falls back to
  streaming. Native stdin advances to EOF on success; injected stdin stays on the service path.
- Linux batches consecutive small regular files (up to 256 files or 32 MiB), pinning each with
  `O_PATH` before reopening it through `/proc/self/fd`. Results are emitted in order, with serial
  retries for deferred files. Other systems process operands sequentially.
- `LC_ALL`, `LC_CTYPE`, `LANG` in that order decide the encoding. Only an explicit UTF-8 codeset means
  UTF-8.
- The column width is fixed from the input sizes before reading, as in GNU `wc`.

## Differences

- Shell completion functions are called `_hwc_complete`. The runner rewrites the name before comparing.

Differences from GNU `wc` are the ones bwc has: `-- -` names a file, unassigned scalars have the UAX #11
width, `--files0-from`, `--total` and `--debug` are rejected, and `POSIXLY_CORRECT` is ignored.

- What happens when a standard stream is closed is the same for all tools: see [Closed standard streams](heme-rt.md#closed-standard-streams-all-tools).

## Files

| Blood | Heme |
|---|---|
| `apps/bwc/count.blood` | `count.rs` |
| `apps/bwc/main.blood` | `main.rs`, `expanded/main.rs` |
| `apps/bwc/count/max_line.blood` | `count/max_line.rs` |
| `apps/bwc/count/width.blood` | `count/width.rs` |
| `apps/bwc/count/words.blood` | `count/words.rs` |

`expanded/` has what `@derive(cli.Command)` and `@derive(cli.Value)` write, as the Blood compiler prints it. See [`heme-cli`](heme-cli.md). The standard library of Blood is [`heme-rt`](heme-rt.md).

## Hand edits

Only `tests/parallel.rs`: use the runtime's filesystem truncate and clock sleep services directly,
report the upstream high-descriptor-limit skip and return, and isolate the unsafe `fork` call for
child tests. Run these tests with nextest, which gives each test its own process.

## Test map

| Blood test file | Tests | Rust | Translated |
|---|---|---|---|
| `apps/bwc/bwc_tests.blood` | 92 | `tests/bwc.rs` | 92 |
| `apps/bwc/fixtures/mmap_table_user_tests.blood` | 1 | `tests/mmap_table_user.rs` | 1 |
| `apps/bwc/parallel_tests.blood` | 12 | `tests/parallel.rs` | 12 |
| Total | 105 | | 105 |

`tests/process.rs` starts the program itself and is not from Blood.

## Verification

For v0.0.28 on macOS ARM64, `cargo nextest run -p heme-wc` passed 113 tests (105 translated
and 8 process tests). Linux-only branches were not exercised. `edits.py check hwc` found no
differences after applying the test patch.

24 comparisons with `bwc` matched stdout, stderr, status and final
input offset for a 9 MiB mixed UTF-8/invalid input, as a file and as seekable stdin starting at byte
11, under `C` and `C.UTF-8` with six flag sets.

### Earlier baseline (v0.0.25)

Checked on Linux x86-64, Linux ARM64 and macOS ARM64:

- Upstream tests: all 93 passed.
- Conformance: `heme-conformance --live hwc`, 104 cases, compared with the Blood binary that runs beside it. No difference.
- 24,000 random runs (arguments, locale and content) gave the same output as Blood.

Instructions and memory on macOS ARM64, against the Blood binary, with 99 combinations of options and inputs, many of them with text that is not ASCII:
0.91 times the instructions and 0.87 times the memory (geometric means). No case takes more than 1.10 times the instructions. The largest ratio of memory is 1.11.

Time on Linux x86-64 (`x86-64-v3`, 4 processors of a shared AMD EPYC 9V74), with the 4 workloads of `benchmarks/workloads/hwc.toml`: 0.89 to 0.97 times that of Blood.

An AMD EPYC 7763 (Zen 3) is an exception. With files of about 90 MB, `hwc` takes 1.2 to 2.4 times as long as `bwc` there, which is 4 to 7 ms more. The kernel copies the file into
buffers that start 16 bytes into a page, and this processor does that at a sixth of its speed. See [Where large blocks start](heme-alloc.md#where-large-blocks-start).

On x86-64 the processor time is up to 1.25 times that of `bwc`, although the time is 0.8 to 0.95 times. The threads of `hwc` overlap more and share cores: pinned to one processor, or to two separate cores, both programs
take about the same processor time (0.93 to 1.06 times), and on the two threads of one core `hwc` takes 1.1 to 1.45 times. Seen on an EPYC 9V45, a Xeon Platinum 8370C and a Xeon Platinum 8573C; a Neoverse-V3 has one thread for each core and shows nothing of it.
