# Independent tiny R4 focused static proof verifier

This is a read-only companion to `../run-focused-provider-portable.py`.
It does **not** build or run Blood, Rust, an application, a provider, or a
test. Install this directory at `instance-origin/focused-replay/verifier/`.
The existing origin and special-origin verifier modules and the two earlier
detached validators are imported from their exact pinned bytes, not duplicated.
Read the parent focused replay README for the compiler source and O2 build
recipe.

## Proof boundary

An accepted same-candidate baseline must be an actual clean portable-wrapper
`--instances app.main provide.blood` run, with exact fixture bytes, immutable
cache, complete command/progress/result receipts, reviewed source and actual
O2 reader/build/tool hashes. In addition, supply a separately independently
accepted **actual R3b** provider report and its independent proof receipt
(`r3b-special-origin-independent-actual-v1`, or an equally exact supported
additive/nested receipt). The prior fixture must be the same two source files.
The verifier checks the complete ordered Link rows and every Calls Pack SHA,
all canonical selected observations and retained proof suffixes, and the exact
two-product root/provider cone. A changed owner, checked-unit digest, proof,
source byte, or unresolved prior proof is refused. No newly generated body
proof is inferred from transport shape.

Use the previously accepted actual prior R3b artifacts (or regenerate them via
the documented R3b proof lane). Their SHA256 values are explicit external trust
inputs. A hash authenticates bytes only relative to the independently obtained
expected hash; it does not by itself prove receipt truth. If no independently
accepted prior body receipt exists, this portable verifier cannot bootstrap a
new semantic proof. **Do not invent one.** A new first-seen body needs the
appropriate actual normal Contract and syntax/checked proof gate.

The index and replay gates recompute the actual bounded Link/DevRow/Calls/
Parameters request metadata and exact canonical prior proof continuity.
For replay, exactly the previous capture and witness are checked; the actual
selected roots and Ready-facet proof are validated independently. Same-capture
raw CheckedUnit/Body/projection digest equality is required for both products.
Base CheckedUnit and opaque Body bytes are not claimed fully reconstructed;
prior accepted selected proof payloads are preserved, not promoted.

A zero/zero close ledger is admissible only for the exact reviewed focused
same-capture source path: these counters observe host closure walks. Source
pins prove that the focused exact-root selection supplies Ready facets without
the whole LinkInputs root. Zero is **not** a claim of no historical compiler
work, complete application closure, or performance improvement. A mixed
zero/positive pair is refused.

The exact previous independently accepted tiny actual data was re-decoded
through this source (see `OBSERVED-VERIFIER-DATA.json`). This is distinct from
a new actual run using the portable wrapper. The latter was **not** performed
in this verification milestone.

## Explicit inputs and workflow

Use canonical absolute paths. New outputs must be outside immutable inputs.
Linux x86_64 with the pinned original Blood tools, exact R4 patch/manifest,
and the prior independent decoder source evidence is required. A different Git
or compiler source remains unverified. In Bash:

```sh
# Select real immutable source/build/fixture paths and independently obtained
# hash values. Do not substitute dummy receipts or change old artifacts.
ORIGIN=/absolute/path/to/instance-origin
FOCUSED="$ORIGIN/focused-replay"
VERIFY="$FOCUSED/verifier/verify_focused_portable.py"
BASE_SOURCE=/absolute/path/to/clean/pinned/official/Blood
BUILD=/absolute/path/to/completed/R4/O2/build
OLD_EVIDENCE=/absolute/path/to/verified/prior/compiler/source/evidence
VALIDATORS="$(realpath "$ORIGIN/../instance-perf")"
READELF="$BUILD/blood-facts-origin-proof-o2"
sha() { sha256sum "$1" | cut -d' ' -f1; }
# In a trusted local build, record hashes when the actual phases complete.
# Keep these expected SHA values immutable; a changed input must fail later.
ELF_SHA="$(sha "$READELF")"
BASE_ARGS=(--origin-root "$ORIGIN" --focused-root "$FOCUSED" --build-dir "$BUILD"
  --blood-source "$BASE_SOURCE" --validator-dir "$VALIDATORS"
  --old-compiler-source "$OLD_EVIDENCE" --git /usr/bin/git
  --reader-sha256 "$ELF_SHA"
  --build-command-sha256 "$(sha "$BUILD/build.command")"
  --build-trace-sha256 "$(sha "$BUILD/build.stderr")"
  --build-check-sha256 "$(sha "$BUILD/check.log")"
  --build-hashes-sha256 "$(sha "$BUILD/build-sha256.txt")"
  --build-tools-sha256 "$(sha "$BUILD/tools.sha256")")
python -B "$VERIFY" review-only "${BASE_ARGS[@]}" --out /absolute/new/source-build-review.json
```

Run the parent portable wrapper's actual baseline phase first, using its
documented explicit actual GO and private fresh output directory. After it
has exited successfully, independently verify it:

```sh
# BASERUN: completed actual portable baseline directory
# PRIOR_REPORT, PRIOR_GATE: external independently accepted actual R3b raw
# and proof receipt, with trusted expected SHA values captured earlier.
# PRIOR_ROOT: the exact immutable prior authored two-source fixture.
# BASERAW/BASECMD/BASERECEIPT: exact actual baseline output SHA256 pins.
python -B "$VERIFY" baseline "${BASE_ARGS[@]}" \
  --run-dir "$BASERUN" --command-sha256 "$BASECMD" \
  --run-sha256 "$BASERECEIPT" --raw-sha256 "$BASERAW" \
  --semantic-prior-report "$PRIOR_REPORT" \
  --semantic-prior-report-sha256 "$PRIOR_REPORT_SHA" \
  --semantic-prior-gate "$PRIOR_GATE" --semantic-prior-gate-sha256 "$PRIOR_GATE_SHA" \
  --semantic-prior-root "$PRIOR_ROOT" --out "$BASE_GATE"
```

Only this accepted output may serve as the baseline gate for the wrapper's
next actual index phase. Run the wrapper with the actual prior command,
result, raw and independent gate hashes. Then independently verify the index:

```sh
# INDEXRUN: completed actual portable index directory.
python -B "$VERIFY" index "${BASE_ARGS[@]}" \
  --run-dir "$INDEXRUN" --command-sha256 "$INDEXCMD" \
  --run-sha256 "$INDEXRECEIPT" --raw-sha256 "$INDEXRAW" \
  --request-sha256 "$INDEXREQUEST" \
  --prior-dir "$BASERUN" --prior-command-sha256 "$BASECMD" \
  --prior-run-sha256 "$BASERECEIPT" --prior-raw-sha256 "$BASERAW" \
  --prior-gate "$BASE_GATE" --prior-gate-sha256 "$BASE_GATE_SHA" \
  --out "$INDEX_GATE"
```

An accepted independent index receipt (schema
`blood2rs-focused-index-proof-v1`) is an explicit prerequisite for supplying
the focused replay witness. After the actual wrapper replay phase:

```sh
python -B "$VERIFY" replay "${BASE_ARGS[@]}" \
  --run-dir "$REPLAYRUN" --command-sha256 "$REPLAYCMD" \
  --run-sha256 "$REPLAYRECEIPT" --raw-sha256 "$REPLAYRAW" \
  --request-sha256 "$REPLAYREQUEST" --witness-sha256 "$WITNESS_SHA" \
  --prior-dir "$INDEXRUN" --prior-command-sha256 "$INDEXCMD" \
  --prior-run-sha256 "$INDEXRECEIPT" --prior-raw-sha256 "$INDEXRAW" \
  --prior-request-sha256 "$INDEXREQUEST" \
  --prior-gate "$INDEX_GATE" --prior-gate-sha256 "$INDEX_GATE_SHA" \
  --out "$REPLAY_GATE"
```

Every phase refuses mismatched input pins or actual receipt, unwitnessed roots,
incomplete evidence, and scope drift. On refusal preserve the original raw
outputs and diagnostics. `historical-data` is a separate read-only data
comparison command: it takes explicit already accepted historical index/replay
raw, prior source/report/gate and hashes. It checks the complete decoded data
results against those prior independent receipts, but intentionally **never**
issues a new trusted portable phase receipt. Run `--help` for its precise
arguments. `test_focused_portable.py --help` gives the independent actual
prior data and synthetic unit-control inputs; synthetic transport controls
do not create actual phase receipts.

Full Switchblade conversion, complete instance semantics, all 17,530 products'
bodies, new focused-capture proof equivalence, and application/host execution are
not claimed here. The separate actual ordinary bounded 32-product proof remains
a different verification scope; this is only the tiny same-capture replay.
