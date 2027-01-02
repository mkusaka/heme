# Native converter generality corpus

Twelve standalone Blood packages; none imports another example or uses Switchblade. Each has two cases, often a contrasting empty, malformed, denied or alternate-provider case. The checked-in `expected/` directories are observations from the official Blood 0.0.28 executable, not outputs of a port.

| Package | Behavior exercised |
|---|---|
| `01-tag-tally` | Split, trim, lowercase Unicode tags, ordered counts and ties |
| `02-run-pack` | Group consecutive words, preserving case and empty arguments |
| `03-stock-json` | Typed JSON decode/encode, default fields and schema failure |
| `04-airlock` | State transitions with enum payloads and rejected events |
| `05-window` | Generic mutable rolling window specialized to two element types |
| `06-price-quote` | One service-consuming call path with two offline providers |
| `07-bounded-sum` | Explicit failure rows for blank, out-of-range, malformed and overflowing inputs |
| `08-note-file` | Filesystem service, copied input fixture, rendered output and missing input |
| `09-child-receipt` | Self-spawn with literal argv, captured streams and propagated exit |
| `10-parallel-histogram` | Fork two jobs on the pool, join and reduce in stable order |
| `11-pixel-mix` | C compilation, scalar FFI ABI and input validation |
| `12-ledger` | Mutable aggregate with rejected transactions and state preservation |

```sh
. "$HOME/.cache/b2r/bin/env.sh"
export B2R_CORPUS_WORK="$HOME/.cache/b2r/work/oracle"
scripts/blood2rs/native/corpus/replay.sh check
# Compare candidate executables named 01-tag-tally, 02-run-pack, etc.:
B2R_CORPUS_BINARIES=/absolute/path/to/converted-binaries scripts/blood2rs/native/corpus/replay.sh check
```

The [Blood regression suite](../tests/regression/README.md) also audits and
attempts Rust emission for all twelve packages using real checked reports.
`conversion-expectations.json` names the known, source-spanned refusals;
it is separate from the recorded expected program behavior. With the converter,
Blood regression runner, and debug runtime libraries already built, replay
only the archived corpus reports without building or running the other suites:

```sh
"$HOME/.cache/b2r/bin/heavy" scripts/blood2rs/native/corpus/check-facts.sh \
    /absolute/blood2rs /absolute/regression "$BLOOD_SRC" "$(command -v rustc)" \
    /absolute/runtime/debug /absolute/checked-corpus-results
```

Pass package directory names after `check` to select a subset. The script acquires one `heavy` slot for the entire run (`B2R_HEAVY` overrides the wrapper path), uses separate scratch build directories with fresh compiler DBs, and isolates the execution environment. Native builds use per-program scratch caches unless private package or object cache overrides are supplied. The only subprocess launched by a corpus program is a copy of that program itself; there is no shell interpretation of its argument in the child case. Execution gets a private HOME, TMPDIR, cwd, and two Blood pool threads. Each invocation is bounded by `timeout` or `gtimeout` (30 seconds by default; override with `B2R_CORPUS_CASE_TIMEOUT_SECONDS`), which signals the candidate's process group. A deadline or kill status is a replay failure, never an expected result. Successful runs remove their scratch directories; failures print the retained directory.

Each case lists one literal argument per line in `args`. A zero-byte file denotes zero arguments; a blank line denotes one empty argument. `in/` contains any initial files in the working directory. `expected/{stdout,stderr,exit}` are exact streams and decimal exit status, and `expected/files/`, when present, is the complete resulting working-directory tree, including any inputs the tool left unchanged. A missing `expected/files/` requires the final working directory to be empty. The corpus file oracle supports ordinary files and directories only: it rejects symbolic links and other special nodes instead of following them or reading their contents.

## Converter routes

Set the reader and runtime environment variables described in the
[native converter guide](../README.md#alternate-sourcefacts-route). Build the
BIR executable using the [checked BIR guide](../bir/README.md). The scheduler
uses a separate `heavy` slot per fixture, so do not wrap it in `heavy` again.
Each result directory must be fresh.

```sh
scripts/blood2rs/native/corpus/schedule.sh surface /absolute/blood2rs "$BLOOD_SRC/std" /absolute/surface-results
scripts/blood2rs/native/corpus/schedule.sh bir /absolute/blood-bir "$BLOOD_SRC/std" /absolute/bir-results
```

The underlying `convert.sh` and `../bir/corpus.sh` suites can also be run
under one `heavy` invocation, for example to replay one fixture directly.

Both routes stage the original sources and replay committed expectations only after a successful build. They retain per-program diagnostics and separately count conversion failures, execution mismatches, and passing programs. Add program directory names to select a subset.

To regenerate reference results deliberately, use `replay.sh record` with **official Blood 0.0.28**, inspect the fixture diff, then run `replay.sh check` from a fresh build. Recording is refused when `B2R_CORPUS_BINARIES` is set. Never update expected results to accommodate a candidate's mismatch.
