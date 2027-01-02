# Switchblade behavior oracle

The oracle is separate from conversion. It accepts two runnable executables on macOS and runs only a fixed set of synthetic, non-windowed operations. Use the same machine, OS, GPU, and local build channel on both sides. If either executable needs application bundle resources, point to the executable in its own complete bundle (the `.build/switchblade` symlink is also supported).

```sh
. "$HOME/.cache/b2r/bin/env.sh"
w="$HOME/.cache/b2r/work/oracle"
compare=scripts/blood2rs/native/compare/Cargo.toml
export CARGO_TARGET_DIR="$w/compare-target"
"$HOME/.cache/b2r/bin/heavy" cargo build --offline --locked --manifest-path "$compare"
original="$w/original/.build/switchblade"
"$HOME/.cache/b2r/bin/heavy" "$CARGO_TARGET_DIR/debug/blood2rs-compare" "$original" "$original"
"$HOME/.cache/b2r/bin/heavy" "$CARGO_TARGET_DIR/debug/blood2rs-compare" "$original" /absolute/path/to/converted-binary
```

Optional trailing case names select a subset. The full suite covers help, version, `ctl` help, unknown flag, missing render argument, all motion traces, an invalid motion scenario, benchmark JSON, calculator render, and a headless daemon with status/search/mode/inspect/screenshot/invalid-op/quit socket requests. The daemon requests are raw newline-framed JSON over the private socket, not CLI reconstructions of those replies. `ctl --help` short-circuits before parsing its trailing `--demo`; the other invocations use the demo option normally. There are no requests to reveal a window, use the system clipboard, or run a command from the results.

Each case gets a fresh mode-0700 scratch directory. Both binaries get the same initial state and the same absolute path within a pair, sequentially; the runner clears inherited environment variables and sets private HOME, Cocoa home, temp, XDG, Switchblade store and socket locations. It also selects the synthetic catalog, sets the render appearance explicitly, and uses reduced motion. It applies deadlines, kills/reaps only its own direct children, and cleans up its own scratch directory. This is isolation for trusted test binaries following the CLI contract, not a sandbox for arbitrary executables.

The runner checks exit codes, compares stdout/stderr and socket responses, and compares the relative filesystem tree including ordinary file bytes and decoded PNG pixels. PNG dimensions and RGBA samples must match exactly, preserving 16-bit precision. PNG compression, ancillary metadata, file mtimes, and permissions are not compared. An absent expected screenshot, nonzero launch failure, malformed JSON/PNG, or missing socket response fails the case even if both sides fail in the same way.

A control request must return exactly one newline-framed reply and close the connection, with a total reply deadline and byte limit. Partial or additional replies are errors, not prefixes to compare.

Only these nondeterministic values are normalized:

- Daemon readiness PID: an OS process identity, verified against the actual child PID before comparison.
- The named time metrics in `switchblade.bench.v1`: timings from a fixed fixture are still sensitive to load, scheduling and the GPU. Metric types/presence and non-timing fields must match; a zero vs. positive distinction is retained for the frame benchmarks, which return zero on unavailable rendering.
- Render stdout's `Metal submit` timing line: the four microsecond durations vary with GPU submission and scheduling. The sample count, units, position of the line, and the rest of stdout still matter.
- The shared offscreen catalog indexing line on render and daemon stderr: only the total milliseconds and the two timing subtotals are normalized. The indexed app and file counts, position, and all other stderr remain exact.

The runner does not apply a fuzzy screenshot threshold or silently ignore socket differences. The comparisons are behavioral observations, not performance benchmarks.

## Reproduce the unsigned baseline build

Use a private copy of the pinned checkout, not the shared source tree. For example:

```sh
. "$HOME/.cache/b2r/bin/env.sh"
w="$HOME/.cache/b2r/work/oracle"
src="$HOME/.cache/b2r/ws/switchblade"
mkdir -p "$w/original" "$w/build-home" "$w/build-tmp"
chmod 700 "$w/build-home" "$w/build-tmp"
git -C "$src" archive HEAD | tar -xf - -C "$w/original"
(
    cd "$w/original"
    git init -q
    "$HOME/.cache/b2r/bin/heavy" env HOME="$w/build-home" TMPDIR="$w/build-tmp" \
        SWITCHBLADE_BLOOD="$(command -v blood)" bash scripts/build.sh --fast --unsigned
)
```

This uses the pinned v0.1.25 source exactly as checked out. That revision uses `VERSION=0.1.0` for local builds; without a release metadata override it prints `switchblade 0.1.0 (local)`. The build leaves macOS's normal arm64 linker ad-hoc signature in place. There is no provisioning or application codesign step. Do not open the bundle; use the oracle instead.
