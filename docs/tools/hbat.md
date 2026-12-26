# hbat

Port of Blood's `bbat` (`apps/bbat` and `pkg/ansi`, v0.0.23): a `cat` clone behind `bat 0.26`'s command line,
with syntax highlighting for 24 languages, git change marks, line ranges and a pager.
The crate is `crates/heme-bat`. The reference is the output of the pinned `bbat` binary, not `bat`.

## How it works

| Part | Upstream | Port |
|---|---|---|
| Highlighting | One hand-written line lexer per language family, byte tables, `LexState` carried between lines | Same lexers, translated and kept close to the original (`src/lex/`) |
| Token to escape | Fused lexer and emitter for C family, JSON, JS, Python and CSS; a token list for the rest | Lexers are generic over `Tokens`, so every language paints directly; a token list only for wrapped, `-H`, `-A`, `--tabs` and escape-holding rows |
| Themes | Escapes baked once per file; equal neighbours share one; color stays open over spaces | Same |
| Line state for `-r` | State-only pass, with shortcuts for lines that cannot open a construct | Same; stateless languages and Blood skip whole 4 KiB blocks |
| Large files | Read-only mapping from 64 KiB; one thread | Same mapping; from 1 MiB, colored output uses up to 8 threads (`src/render/parallel.rs`) |
| SIMD | Explicit 32-byte vectors | `memchr`, fixed 32-byte copies and autovectorized counting; no hand-written intrinsics |
| Pager exit during a blocking `open` or `read` | Helper thread sends `SIGCHLD` to interrupt the call | The blocking call runs in a helper thread; the main thread checks the pager every 50 ms |

Parallel rendering cuts the file into 256 KiB blocks, renders each one as if no construct were open, and compares that
guess with the real state while writing in order. A wrong guess renders the block again. It needs the whole file
selected (`-r`, `-d` and `-s` stay sequential) and no escape stripping. Memory grows by the buffered blocks.

`git diff -U0` runs only when `.git` exists in a parent directory. Replies over 4 MiB and hunks past line 4,194,304
are dropped whole.

## Behavior worth knowing

All of these come from `bbat` and are kept.

- `-l` and themes that do not exist exit with 1; other command line errors exit with 2.
- `--strip-ansi=auto` does nothing on a raw pipe, because that path never picks a language.
- `--completions SHELL` and `--help-all` are hidden and unfinished: they print their text as an error and exit with 2.
- `\é` in a string colors only the first byte of `é` as an escape.
- Options after the first `--help` or `--version` are still validated.
- `--color=always` on binary input prints a warning instead of the content.
- Widths follow Unicode 18.0.0, one scalar at a time, so an emoji ZWJ sequence counts each part.

## Differences

- Names in messages: `hbat` instead of `bbat`, including the functions in the completion scripts.
- If a pager quits early, up to one more 256 KiB chunk of standard input may have been consumed.
- A `SIGPIPE` disposition of "ignore" inherited by `hbat` is not passed on to the pager; it starts with the default.
- Colored files from 1 MiB use more memory and slightly more CPU time in exchange for less wall time.

No option is unimplemented. Windows is not supported.

## Verification

- `conformance/cases/hbat.toml`: 447 cases, no known divergences. Every language with LF, CRLF, wrapping and a range
  start; every theme at three color depths; every style component; invalid values for every option that takes one.
- `crates/heme-bat/tests/cli.rs`: terminal output, pager exit status and early quit, FIFOs, Ctrl-C, closed descriptors,
  broken pipes, git repositories, and two randomized invariants (colors never change the text; parallel output equals
  sequential output).
- Randomized comparison with the `bbat` binary, using generated sources and options: more than 10,000 small inputs and
  65 inputs of 1 MiB or more, without a remaining difference. This harness needs the oracle, so it is not in the repo.

Linux is only type-checked (`x86_64-unknown-linux-gnu`). The golden file and all comparisons are from macOS ARM64.

## Performance

Provisional, macOS ARM64 under heavy unrelated load (5 runs, medians). Do not publish these.

| Workload | bbat | hbat | Peak memory (bbat / hbat) |
|---|---|---|---|
| highlight-rust | 173 ms | 47 ms | 17 / 54 MiB |
| decorated-json | 78 ms | 40 ms | 16 / 50 MiB |
| small-file | 16.7 ms | 16.1 ms | 3 / 2 MiB |
| plain-pipe | 19.0 ms | 13.6 ms | 3 / 2 MiB |

On one thread `hbat` needs more CPU than `bbat`: about 1.1 to 1.9 times in these and earlier runs. The fused emitters of
the original are faster per byte; the gain in wall time comes from the threads.
