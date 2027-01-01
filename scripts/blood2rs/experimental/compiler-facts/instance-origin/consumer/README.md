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
unaltered generator output. **The later exact original-source Blood comparison also passed**, on the
separate pure verification slice described below. These are synthetic
same-input probes of unchanged original functions, not the application
or a full behavioral equivalence proof. No whole `parse_cli` or `main` conversion claim.
`parse_mode_arg` still refuses the missing exact `ViewMode.parse` dependency
outside this two-file manifest. Two further original pure roots were subsequently audited, generated
together, and compiled/tested using the same native v26 snapshot and
actual Normal8 facts: `switchblade.cli_is_help_flag` and
`switchblade.cli_is_subcommand_word`. The combined, unedited generated
Rust SHA-256 is `e7335c5219b75db29ce943ce93339682f49eedf846f7f7b1606c0a93579b3157`; actual Rust
native tests 2/2 passed with 45 more synthetic input assertions. The
second pair has no original Blood runtime comparison yet.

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
was independently reproduced and actually used for the official
stock Blood native tests.

```sh
python3 -B prepare_cli_probe.py --switchblade "$SWITCHBLADE" --blood "$BLOOD_SRC" \
  --git "$GIT" --git-sha256 "$GIT_SHA" --cases "$PWD/cli-cases.json" \
  --out "$PROBE_SRC"
```

This fixture is not the original application and cannot establish that
the original application's CLI, services, or GUI have complete behavior
parity. Use separate fresh DB/cache; first list only the two exact test names.
The official selection-only `--list` does **not** project a tier before
Link/case ABI resolution; the observed tier was blank. The initial
TargetPure-only listing gate's refusal was retained, not turned into a
fake listed tier. A separate actual R3b static `--batch` on the exact
pure source proved the two test DefIds and original bodies, 46 typed and
46 checked target calls, 46 actual assert operations, complete
effect-free Access, and only the expected original nominal/pure
string/Show/assertion references. With those exact source and selection
proofs, the subsequently actual native run returned 2/2 uncached
passes, no process tests, actual `Pure` tier (official tier 0,
deterministic/no capability/no target read), and the same test IDs,
compiler/head/target. A separate read-only postvalidation preserved the
earlier overly narrow TargetPure-only postgate refusal and independently
verified the actual Pure receipt. No native tests were rerun to alter
those observations.

The two original-source Blood probes and the two generated Rust probes
therefore both passed the same exact **46 synthetic input assertions**.
The final actual paired proof SHA-256 is
`57fbc04c0bd27e7f5960b1cef75cb042862030d67e859dcb6925739d4c8fe222`;
stock raw native SHA-256
`9d8d26d369bfb50f5daa4e0904eb600c6603167014f85ce40d92322fb9bdbcb1`.
This is not an original authored Switchblade test-suite result.

The actual commands on the isolated probe, with separate fresh private
HOME/cache/pkg-cache/DB, offline, official Blood 0.0.28, explicit local
Clang/mold, one worker/thread and native test verifier cache disabled:

```sh
# Selection only; no --engine flag with --list.
(cd "$PROBE_SRC" && "$BLOOD" test --offline --json --exact --db "$TEST_DB" \
  app/cli_origin_probe_tests.blood -k "origin CLI value flag exact paired inputs" \
  -k "origin CLI diagnostic text exact paired inputs" --list)
# Independently validate the exact static source from the reviewed R3b reader.
(cd "$PROBE_SRC" && "$R3B" "$PROBE_SRC" "$STATIC_DB" --batch \
  app/cli_args.blood app/cli_origin_probe_tests.blood)
# Only after exact list identity and the independent checked-source gate:
(cd "$PROBE_SRC" && BLOOD_NO_VERDICT_CACHE=1 "$BLOOD" test --offline --json \
  --exact --db "$TEST_DB" app/cli_origin_probe_tests.blood \
  -k "origin CLI value flag exact paired inputs" \
  -k "origin CLI diagnostic text exact paired inputs" --engine native --timeout 60)
```

Retain each actual raw receipt and clean bounded-operator result
separately. `verify_cli_static_receipt.py` and
`verify_cli_paired_receipts.py` are explicit-path **exact actual cohort
replay** gates (not generic acceptance of a different run); their
portable invocations reproduced the original accepted proof receipts
byte-for-byte. Use their --help for the saved raw/result directory
arguments. They check the original official source schema for tier
semantics, exact static caller coverage, no process and actual uncached
native results, and exact Rust test crate prefixes/cases. Never execute
any application entrypoint here.

For the additional two classifiers repeat the manifest adapter with
`--file src/control/control_host.blood --file src/control/control_opencode.blood`
in addition to the first two files; pass the two classifier roots
together to `--manifest`. `cli-related-cases.json` and
`generate_cli_related_rust_tests.py` reproduce their exact 45-input Rust
test crate. `prepare_cli_related_probe.py` creates a separate
source-coordinate-preserving pure original classifier verification
slice from the pinned original Git source and the actual independent
syntax report, reusing only the exact pinned std sources. Its source
preparation passed; original Blood execution of this second slice
remains separate.

`test_consumer_replay.py` exercises synthetic source-recipe invariants only;
no actual compiler or target execution is claimed by the branch CI.


## Pure lexical provider conversion, including transitive local needs

The separate opt-in provider consumer advances from one scalar provider
(v5), through nested lexical shadow/restoration (v6), to a statically
bound pure transitive need (v7). Each fixture was actually compiled
through the native emitter, with unchanged generated Rust and one
same-input authored Blood/Rust test passing independently. v7's four
selected checked products are in its exact four-product root cone of
464 observed Link products; it preserves the actual enclosing
Source.One captured by Facade.Bound while direct inner Source.Two
shadows and restores separately. The generated Rust uses a safe
mutable receiver borrow, retains trapping arithmetic and forbids
unsafe code. Rust and Blood each passed the original assertion 1121u64;
the Blood test was Pure/uncached. Six earlier native tests, four
previous generated snapshots and ten actual mutated proof refusals
were also checked. The compiler's conservative root
`deterministic=false` flag is retained, not reinterpreted.

See the [exact v7 source and reproduction](local-provide/LOCAL_PROVIDE_V7_REPRODUCTION.md).
This does not implement arbitrary service dispatch, foreign providers,
host effects, or the original application's main.
