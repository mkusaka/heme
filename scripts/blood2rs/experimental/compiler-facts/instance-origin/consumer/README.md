# Original CLI pure conversion experiment

This is a separate, opt-in **experimental consumer snapshot**, not an
upgrade of the normal native converter and not whole Switchblade conversion.
Fixed source: Switchblade v0.1.25 `2398cb866bc79787ecbebb255540b96c3591e1c4`;
Blood v0.0.28 `c3b7430d145ebedb7248e0b92a86780d14c8c211`.
No application or host I/O was executed.

## Actual evidence

The actual R1 ordinary combined batch for the first eight additional source
files completed in 56.222 s, rc0, no resource guard. Its 16 actual facts/syntax
records have raw SHA-256
`bc8008576fa5277f9642738b6769d22618db3102c8988c9e2c378773ac9fe040`.
The separate actual structural receipt SHA-256 is
`845d122738096c1a6e56867a2c9b6e0e32cb897fab7b51a700cfcd0246d5cdf9`.
The files `src/app/app_types.blood` and `src/cli_args.blood` passed its
strict structural checks (no detached-parent exception needed). Its
independent v26 source syntax manifest SHA-256 is
`e8151c30826444710012988d976f212efc7f02b251c74c6f262eb6bb1c4c0c82`.

The previously built native v26 experimental consumer, source checkpoint
`fd03956650f8f787d46beefeaf012ca0e6a50b114cb7c34c55c680f3f9cca0f5`,
ELF SHA-256
`8139b00983c3cabf566942ce6a3f831542e38226ee02e18d0f9258a87e6661da`,
then audited and **generated Rust from two original pure roots**. The
selected original declarations include `CliProblem` (enum), not a
handwritten replacement. No edits to either generated Rust file were made.

| Original root | Generated Rust SHA-256 | Actual Rust test |
|---|---|---|
| `switchblade.cli_takes_value` | `b8df52d54a43045d81eb07be733f251a11b18431947cf2c53d795f347442229b` | 1/1, 40 synthetic flag inputs |
| `switchblade.cli_problem_text` | `44e0936067168b3855b46105f45f46d49923f34ca6f7c600c4bf26caf288893b` | 1/1, 6 synthetic message inputs |

Rust 1.100.1, Clang 19, mold, edition 2024, opt-level 2, overflow checks on,
one codegen unit, one test thread. The test harnesses were appended to the
unaltered generator output. **The original Blood same-input tests were only
prepared at this checkpoint, not executed.** This is not a paired behavioral
equivalence claim. No whole `parse_cli` or `main` conversion claim.
`parse_mode_arg` still refuses the missing exact `ViewMode.parse` dependency
outside this two-file manifest. Two further pure CLI roots also passed actual
emission audits; those audits did not write/run Rust and are not counted above.

## Reproduce the exact limited consumer

Require the public Heme commit
`459c2bebdb0d40855aaae7d7b68ee36b74dbf796c454ae4256cc81ad6559b9c8`
in a local Git checkout, and an explicitly reviewed Git executable.
The snapshot patch contains only the five changed root .blood files; the
tiny seven-file package is isolated from the normal converter and its stage
package. Preparation was actually replayed and all seven postimage SHA-256
values matched. This reconstructs the source bytes of the tested emitter,
not a new claim of a bit-identical ELF build.

```sh
python3 -B prepare_native_snapshot.py --heme "$HEME" --git "$GIT" \
  --git-sha256 "$GIT_SHA" --manifest "$PWD/native-v26-verified-emitter-snapshot.json" \
  --patch "$PWD/native-v26-verified-emitter-snapshot.patch" --out "$NATIVE_SRC"
```

Build the isolated root with official Blood 0.0.28 and its pinned bundled
std-store, outside the source checkout. Use a fresh private HOME, cache,
package cache and DB, local Clang 19/mold, offline environment
(`BLOOD_OFFLINE=1 BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=128
BLOOD_DEV_CC=clang BLOOD_TEST_CC=clang BLOOD_USE_MOLD=1`).
Set `BLOOD_CC` and `CC` to the exact reviewed Clang path; no network or host
application needed.

```sh
(cd "$NATIVE_SRC" && "$BLOOD" load --stage-only --db "$CHECK_DB" .)
(cd "$NATIVE_SRC" && "$BLOOD" check --offline --json --all-errors --db "$CHECK_DB")
(cd "$NATIVE_SRC" && "$BLOOD" build --offline --dev --db "$BUILD_DB" -o "$EMITTER")
```

The ordinary query inputs come from the exact previously captured Normal8
cohort, not from a handwritten semantic manifest. The adapter verifies the
complete frozen 2,267-file original source map, raw/independent receipt,
and v26 syntax bytes. It copies actual facts, adding only the three
provenance fields; it actually replayed the two original normalized facts
files byte-for-byte. It intentionally refuses a different actual data
cohort, rather than silently bless it. Fresh outputs are required.

```sh
python3 -B prepare_cli_conversion_manifest.py --workspace "$PROJECTION/pinned" \
  --projection "$PROJECTION/projection.json" --raw "$NORMAL8_RAW" \
  --gate "$NORMAL8_GATE" --syntax-manifest "$SYNTAX8/manifest.json" \
  --syntax-directory "$SYNTAX8" --file src/app/app_types.blood \
  --file src/cli_args.blood --out "$EMITTER_INPUT"
(cd "$PROJECTION/pinned" && "$EMITTER" --audit "$EMITTER_INPUT/manifest.json" \
  "$NEW_AUDIT" switchblade.cli_takes_value)
(cd "$PROJECTION/pinned" && "$EMITTER" --manifest "$EMITTER_INPUT/manifest.json" \
  "$NEW_GENERATED" switchblade.cli_takes_value)
python3 -B generate_cli_probe_rust_tests.py --cases "$PWD/cli-cases.json" \
  --root cli_takes_value --generated "$NEW_GENERATED" --out "$TEST_CRATE"
"$RUSTC" --edition=2024 --test --color=never -C opt-level=2 \
  -C overflow-checks=yes -C codegen-units=1 -C "linker=$CLANG" \
  -C "link-arg=-fuse-ld=$MOLD" "$TEST_CRATE" -o "$TEST_BIN"
"$TEST_BIN" --test-threads=1 --nocapture
```

Repeat with fresh paths and root `switchblade.cli_problem_text`.
Actual generated Rust SHA and synthetic test crate SHA are pinned in the
test-harness adapter. Use a local Linux resource guard for every compiler
process (observed emitter and Rust compile caps 1 GiB, 120 s). This
experimental path has not been validated with another target, toolchain,
or revision.

## Prepare a corresponding original Blood pure verification slice

The test preparation script reads exact Git blobs at the two fixed original
pins; it preserves the three selected original declaration byte ranges and
their offsets without rewriting them. Unselected source bytes are masked
only in a separate **verification** workspace, and the 681 official std
source files are reproduced from exact Git blobs. The original app
checkout is not modified. The synthetic tests use the same 46 inputs as
the Rust tests. The prepared 685-file workspace SHA-256
`9460a027c9bd12b02ebf1cedde49af36bad8e6b0bfb71c368e4c6f930786d330`
was independently reproduced; runtime Blood proof is pending.

```sh
python3 -B prepare_cli_probe.py --switchblade "$SWITCHBLADE" --blood "$BLOOD_SRC" \
  --git "$GIT" --git-sha256 "$GIT_SHA" --cases "$PWD/cli-cases.json" \
  --out "$PROBE_SRC"
```

This fixture is not the original application and cannot establish that
the original application's CLI, services, or GUI have complete behavior
parity. Use separate fresh DB/cache; first list only the two exact test names
and require the official `TargetPure` / no-process selection before any
actual native test run. Never run any application entrypoint here.

`test_consumer_replay.py` exercises synthetic source-recipe invariants only;
no actual compiler or target execution is claimed by the branch CI.
