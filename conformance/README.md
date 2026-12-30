# Conformance

`heme-conformance` runs the same cases against the Blood and Heme binaries and compares the exit code, signal, stdout, stderr, and any selected files.

```sh
cargo build --release
target/release/heme-conformance hwc            # compare with the recorded golden (same as CI)
scripts/build-blood.sh .blood hwc              # build the pinned Blood tool
export HEME_BLOOD_BIN=$PWD/.blood/bin
target/release/heme-conformance --live hwc     # run the Blood binary and compare
target/release/heme-conformance --record hwc   # rewrite the golden from the Blood binary
```

- Cases live in `cases/<binary>.toml` and goldens in `golden/<binary>.json`. Never edit a golden by hand.
- `--heme-dir DIR` selects binaries from another profile; `--filter TEXT` selects a subset of cases.
- See `Case` in `src/main.rs` for every field. `escape = true` enables `\xNN`.
- In stderr, tool names and binary paths are rewritten to the Heme name, and the version after the name to `<version>`. In stdout this happens only with `rename_stdout = true`.
- Use `sort_lines` only where the output order is unspecified.
- Keep known differences as `divergence = "reason"`. A divergence that starts matching is reported as a failure.
- Goldens are recorded with the pinned Blood release on macOS ARM64. Put OS-dependent cases in Rust integration tests.
- For a new release, use [the staged updater](../scripts/blood2rs/README.md#updating-a-release). The compiler checksums live in `upstream.toml`; keep `.heme-pin` with cached reference binaries.

The pinned upstream is described in `upstream.toml`.

## Checking on CI

Work that is not ready for `main` can use the machines of GitHub: push a branch `verify/NAME` with a file `.verify/jobs.json`.
[verify.yml](../.github/workflows/verify.yml) runs each entry on Linux x86-64, Linux ARM64 and macOS ARM64, all at once.

```json
[
  { "name": "tests", "run": "cargo nextest run -p heme-sed --profile ci" },
  { "name": "live", "blood": true, "run": "cargo build --release -p heme-sed -p heme-conformance && target/release/heme-conformance --live hsed" },
  { "name": "miri", "on": ["linux"], "nightly": "nightly", "minutes": 120, "run": "cargo +nightly miri test -p heme-alloc" }
]
```

`on` picks from `linux`, `linux-arm` and `macos`. `blood` provides the pinned Blood tools in `$HEME_BLOOD_BIN`. Files in `.verify/out` are kept
for seven days. These machines are shared and have no counter of instructions, so never take measurements there. Delete the branch
afterwards, and never merge `.verify/`.
