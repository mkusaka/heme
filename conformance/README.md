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
- Goldens are recorded with Blood v0.0.23 on macOS ARM64. Put OS-dependent cases in Rust integration tests.

The pinned upstream is described in `upstream.toml`.
