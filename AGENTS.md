# Heme

Rust ports of 20 command-line tools written in Blood. The pinned upstream is described in `conformance/upstream.toml`.

## Rules

- Write everything in this repository in English: docs, comments, test names, and messages.
- The observed behavior of the pinned Blood binaries is the compatibility baseline. If Blood itself differs from the original CLI, document the difference instead of fixing it.
- Port Blood one to one: keep its algorithms, data structures, fast paths, and parallelism. Write idiomatic Rust, but do not simplify the design away.
- Port Blood's tests one to one as well: every upstream test gets a Rust test with the same inputs and assertions, under a recognizable name. List each test that cannot be ported, with the reason, in `docs/tools/<name>.md`. Conformance cases come on top of these and do not replace them.
- Replace a part with a Rust crate only when its behavior is identical and measurements show it is at least as fast as Blood. Record every replacement in `docs/tools/<binary>.md`.
- Never wrap the original CLI or a Blood binary.
- Never ignore an unimplemented option silently: report it on stderr and exit non-zero.
- Give every `unsafe` block a `// SAFETY:` comment and keep it small (enforced by clippy).
- Every crate must be installable on its own. Extract code into `libs/` only once two or more crates actually duplicate it.
- Targets are Linux x86-64, Linux ARM64, and macOS ARM64. Put OS-specific code behind `cfg` and keep a path for other systems.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run --workspace
cargo shear
cargo build --release && target/release/heme-conformance <binary>
```

For faster local iteration, [Ohm](https://github.com/astral-experiments/ohm) can run the same commands as `cargo +ohm <command>`.
It is experimental and may be unsound, so use the official toolchain for final checks, benchmarks, CI, and releases.

See `conformance/README.md` for adding cases and `benchmarks/README.md` for measurements.

## Records

Keep each tool's analysis, limitations, differences, and verification results in `docs/tools/<binary>.md`, and progress in `docs/STATUS.md`.
Add what a port shows about Blood and Rust in general (speed, memory, system calls, expressiveness) to `docs/blood-vs-rust.md`, with the evidence.
After a change that affects speed or memory, measure again and let `benchmarks/summary.py` update the table in `README.md` and `benchmarks/RESULTS.md`; never edit them by hand.
A finished implementation alone does not make a port complete. Do not state performance that has not been measured.
