# Origin and full Link inventory experiment

This is a **static compiler evidence experiment**, not the normal Blood-to-Rust
converter. The verified native conversion workflow remains documented in
[DIRECT_CONVERSION.md](../../../native/stage/DIRECT_CONVERSION.md).
It is built on the preceding [instance performance experiment](../instance-perf/README.md).
Do not replace the stock Blood toolchain or reuse a query store with another
producer revision. The application is not built, linked, or executed here.

## Scope and previous blocker

* Original Switchblade v0.1.25 commit
  `2398cb866bc79787ecbebb255540b96c3591e1c4`.
* Official Blood v0.0.28 source commit
  `c3b7430d145ebedb7248e0b92a86780d14c8c211`.
* The fixed root is `switchblade.main`, with the same five requested source
  files and exact complete staged source/provider cache as the preceding
  performance experiment.
* The original report had 78 distinct products selected by those files,
  including 35 independently checked closed-instance proofs and 43
  unavailable proofs. The old schema did not expose exact refusal reasons.
  The 43 are **not** an unsupported-function or executed-runtime count.

The new additive producer records the actual observed compiler origin,
capture/refusal conditions, and full static `LinkInputs.units` inventory.
It preserves existing Instance proofs separately from new Plain proofs.
An ordinary Plain origin is never represented as an Instance with a guessed
canonical origin key. The narrow new Plain proof uses either actual sealed
Concrete Access analysis with exact lineage/slot correspondence, or the
actual Value solve. Unknown and excluded product kinds remain explicit.
The appended Pack fields are checked against their actual bytes before
reporting the previous schema boundary; do not treat the full new packed
unit digest and its old-schema prefix digest as interchangeable.

The complete static Link inventory is also **not** runtime coverage,
complete checked-body coverage, or a proof that every selected product can
be emitted in Rust. The whole native/Rust/host application claim remains
false. In particular, even an acquired entry proof must still pass the
native emitter's service/layer/provide and other lowering rules.

## Actual R1 checkpoint

The official isolated check returned zero diagnostics, and the exact O2
reader build succeeded (294 LLVM tiles, including 273 O2). The actual
reader SHA-256 was
`d2063cd3afeeec1fb07a3d52e33973cc103a5646002d5937c297b7008b673b72`.

On the same fixed five-file full static root query, using four compiler
workers, a fresh DB and the unchanged staged workspace/provider cache,
the new report completed in 134.829 s with compiler rc0 and no guard.
The output is larger and has a different schema, so this is not a
like-for-like performance improvement claim.

- The actual raw report has 78 selected products, SHA-256
  `8bef1c1fb19bae2cbdd72f1d5b2994e51741e0e93c01cb112ca89ee12f834797`.
  All 78 prior ordered request/Link identities and prior Pack-prefix
  digests matched. All 35 prior closed Instance proofs matched exactly.
- The new reader reported 39 Plain proofs (38 actual sealed Concrete
  Access analyses and one actual Value solve). The first independent
  verifier accepted 38 and refused one ambiguous packed-Facts table
  location. A **separate** independent complete Facts-field decoder
  resolved the exact offset on the same unmodified raw bytes and accepted
  all 39. The initial refusal remains a distinct retained receipt.
- Thus **74/78 independently checked products** in this selected scope,
  including the actual Plain proof of `switchblade.main`. The remaining
  four actual failures are three operation captures and one lifted
  callback, with observed origin and capture reason:
  `switchblade.IdxDirGuardOs`, `switchblade.PluginEntropyLive`,
  `ui.Eq_for_ImeCursor`, and the lifted specialization of
  `switchblade.SearchIndex.apply_delta_tsv_filtered`.
- The full actual static Link inventory contains **17,530 distinct
  products**, 13,110 definition IDs and 698 source files. Independent
  verification reconstructed every 17,530 ready Calls Pack SHA.
  On the measured Linux target, 17,284 products are reachable by exact
  observed static call edges starting at the entry; the other 246
  retained products are not an observed execution count.
- The confirmed source inventory splits into 12,448 original
  Switchblade products, 5,073 standard-library products, and nine
  locked provider products. Outside the original capture are 17,443
  products with 692 exact new local source paths plus nine exact
  locked-provider source products requiring a different capture
  boundary. They have **not** all been checked or lowered to Rust.
- Ordinary-report regression: all 25 previously verified files / 50
  actual report records (fixture, Spring, Matcher, Authority, Plugin)
  were byte-identical to the actual prior Rev3/O2 outputs. This
  intentionally preserves the known prior Plugin private-binding
  contradiction; the visibility fix is not part of R1.
- A new actual combined normal query over the original five entry files
  completed in 62.432 s (rc0, no guard). All 75 prior legacy table
  values and five combined syntax reports matched the original
  split-round raw reports exactly. This separately produced 234
  Contract rows, 398 place graphs, 26 open-template rows, 51 evidence
  rows, and eight provide checks. These are actual compiler facts,
  not a claim every row is consumable by the Rust emitter.
- A distinct actual old native-emitter audit of the same original entry
  with the retained old checked facts and current actual Surface
  projection refused `provide` in `switchblade.main`. The five-file
  full-declaration audit had 212 unique declarations, 137 audit-emitted
  and 75 not emitted (77 diagnostic rows). This is a different
  population from the 78 selected Link products and is not a Rust
  compilation result. Repeating the audit on the new actual R1 facts
  with the same emitter and exact Surface bytes yielded 138 audit-emitted
  and 74 not emitted (76 diagnostics): only `switchblade.IdxDirGuard`
  gained a service declaration, and entry `provide` still refused.
  A minimal actual local provider fixture has
  verified caller evidence and a Plain entry, but still lacks the
  operation body proof at R1.

## Reconstruct and build the exact producer

All commands use local checksum-verified inputs and a fresh external
scratch directory. See the preceding experiment for official toolchain
setup and full static workspace staging. Do not apply this patch to an
unreviewed source revision.

The cumulative patch SHA-256 is
`f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2`.
The exact 3,223-file reduced-source manifest SHA-256 is
`c882661c15092a1cee8d161537ef594e6a3b30b35e7eabd5b1bdc5c9ef4de692`.
The upstream compiler source license is retained at
[LICENSE-BLOOD.txt](../LICENSE-BLOOD.txt).

```sh
HERE=$(pwd -P)
WORK=/abs/fresh/external-scratch
python3 -B "$HERE/prepare-origin-candidate-source.py" \
  --blood-checkout /abs/clean/blood --out "$WORK/producer-source" \
  --patch "$HERE/compiler-origin-proof-r1.patch" \
  --manifest "$HERE/origin-proof-r1-source-manifest.json" \
  --patch-sha f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2 \
  --manifest-sha c882661c15092a1cee8d161537ef594e6a3b30b35e7eabd5b1bdc5c9ef4de692

export B2R_BASE="$WORK/producer-source"
export B2R_MANIFEST="$HERE/origin-proof-r1-source-manifest.json"
export B2R_MANIFEST_SHA=c882661c15092a1cee8d161537ef594e6a3b30b35e7eabd5b1bdc5c9ef4de692
export B2R_PATCH="$HERE/compiler-origin-proof-r1.patch"
export B2R_PATCH_SHA=f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2
export B2R_SOURCE_COUNT=3223
export B2R_OUT="$WORK/producer-build"
export B2R_STOCK_BLOOD=/abs/official/blood
export B2R_LLVM=/abs/libLLVM.so.19.1
export CC=/abs/clang-19
bash "$HERE/run-origin-o2-selfbuild.sh" plan
# Only after checking available memory/disk and the printed command:
export B2R_APPROVED_BUILD=exact-origin-proof-o2
for phase in prepare load check build; do
  bash "$HERE/run-origin-o2-selfbuild.sh" "$phase" || exit
done
```

The recipe uses the official `blood build --dev --opt 2 --lto off --pgo off
--offline` route and fresh private database/cache/home. It keeps the
hard resource guards, validates the exact source and tool pins, requires
actual successful check/build exits, and refuses a build without actual
LLVM O2 tile evidence.

## Static query and downstream boundary

Use the exact staged workspace and provider cache prepared by the previous
experiment. The existing bounded `../instance-perf/profile_static_instance.py`
launches the same static entry query. Supply the new reader and patch SHA-256
explicitly. It is expected that the historical Rev3 schema validator refuses
the additive origin report; keep that refusal and the unmodified raw data.
The new [independent origin validator](verifier/README.md) must establish
acceptance for the new schema. A clean process exit alone is insufficient.

```sh
HERE=$(pwd -P)
PERF="$HERE/../instance-perf"
python3 -B "$PERF/profile_static_instance.py" \
  --workspace /abs/projection/pinned --package-cache /abs/projection/pkgs \
  --manifest /abs/projection/projection.json --manifest-sha "$PROJECTION_SHA" \
  --blood-source /abs/clean/blood --git /abs/git --git-sha "$GIT_SHA" \
  --validators "$PERF" \
  --instance-validator-sha fb667a2dd1ec2f00e9114aa5f43f477bf94ba9a9a3450c144ba8fa6f3c73fd45 \
  --place-validator-sha 64c9c099312748847e363a3e1144a93bb39112a715102159288d4cb7b07ddf77 \
  --target full-entry --reader /abs/producer-build/blood-facts-origin-proof-o2 \
  --reader-sha "$READER_SHA" --patch "$HERE/compiler-origin-proof-r1.patch" \
  --patch-sha f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2 \
  --out /abs/fresh/separate-full-entry-run --jobs 4 --threads 4 \
  --timeout 750 --as-mib 4608 --ram-floor-mib 4096 --disk-floor-mib 5120
```

Use a fresh output directory outside the tool, patch, validator and
workspace roots. The historical wrapper may return 1 for the new
schema even when the actual child exit is 0; inspect the separate
receipts and replay the new independent validator, not the exit alone.
The independent verifier accepts explicitly pinned actual prior and new
source/run/build/Surface evidence; no archived private data is required
by the source code or included with this branch.

Additional source capture can be planned from the actual full inventory and
its independent proof receipt using `plan_link_capture.py`. It accepts only
exact projected local paths, never a qualified-name or basename guess.
Mounted source or unlocated source remains a separate blocker. File-based
capture may select additional definitions; a subsequent query must verify
the full static Link inventory again and keep resource limits.

For the measured Linux entry we independently verified an ordered plan of
74 bounded file groups (three groups exceed the initial 256-product
bound because the file alone is larger). The first group contains eight
actual source files and 243 product identities, beginning at the exact
entry-call distance of one. The nine locked-crypto products have an exact
verified provider-cache source site, but the existing workspace-file
capture command cannot select that separate cache site as a local
workspace source. They are retained as a distinct blocker.

```sh
# These paths are the exact retained static query inputs and independent
# receipt, not data to be supplied or inferred by the planner.
python3 -B plan_link_capture.py \
  --report /abs/run/cold/stdout.json --report-sha "$RAW_SHA" \
  --gate /abs/new-independent-receipt.json --gate-sha "$GATE_SHA" \
  --projection /abs/projection/projection.json --projection-sha "$PROJECTION_SHA" \
  --run-root /abs/run/cold/root --source-root /abs/projection/pinned \
  --run-package-cache /abs/run/external/pkgs --frozen-package-cache /abs/projection/pkgs \
  --prioritize-entry --out /abs/fresh/plan.json
python3 -B plan_link_capture.py projection \
  --plan /abs/fresh/plan.json --plan-sha "$PLAN_SHA" \
  --projection /abs/projection/projection.json --projection-sha "$PROJECTION_SHA" \
  --batch 0 --out /abs/fresh/batch-1-projection.json
```

The derived manifest retains the entire original frozen workspace and
provider-cache maps. It changes only the selected source files, target
label and capture-plan provenance. Passing it to the existing bounded
static runner does not itself establish acceptance of the new capture.

### Actual first expanded capture

The new projection was executed through the same static runner, using
the same R1 reader and original complete source/cache, four workers, and
the same memory/time limits. The query returned compiler rc0, no guard,
114.529 s. The new raw SHA-256 was
`65ccf60603f6c4cc44987465e0b8d9947b2dc7443056ddfce0c388d99040e7c9`.
The historical oracle refusal is retained and a separate actual
independent `verify_expanded.py` replay accepted the following:

* All **243/243 planned products** actually appeared, from 282 selected
  definition IDs and eight exact source files. No scope miss, additional
  unplanned product, or overlap with the initial five-file selection.
* The whole ordered 17,530-product static inventory / actual Calls
  stayed unchanged, apart from the requested selection flags and
  the exact run-root path prefix.
* 188 independently checked: 99 Instance, 89 Plain. The producer
  also reported a 90th Plain proof that the independent gate refused
  (`switchblade.mcp_args_object_json`, projected detached place shape).
  The other 54 actual rows remain unavailable with `capture_op`.

The separately executed `merge_link_capture.py` accounting of the
two actual independently verified reports obtained **321 selected
products: 262 independently checked (134 Instance + 128 Plain),
59 not independently checked**. It retains all other 17,209
inventory products as not captured. There are 13 exact source files
and 516 selected definition IDs across these two captures.

A later [separate strict variant-field materialized drop-only revalidation](variant-drop/README-variant-drop.md)
accepted the previously refused `switchblade.mcp_args_object_json` row
without modifying producer bytes or synthesizing parent edges. The
read-only accounting merge was then rerun against that distinct actual
receipt (SHA-256 `d606e2e38002d8a0014ed42e20e54db4c4c81a6442425249472c93a8f11eb4d7`):
**263 independently checked (134 Instance + 129 Plain), 58 not
independently checked, 17,209 still not captured**. The original 262
receipt remains valid as the earlier narrower gate. This is
not a conversion percentage, a synthesized accepted compiler
report, or a Rust/host execution result.

```sh
# Supply the independently accepted actual base and expanded receipts.
python3 -B merge_link_capture.py \
  --base "$BASE_RAW" "$BASE_RAW_SHA" "$BASE_GATE" "$BASE_GATE_SHA" \
    "$BASE_PROJECTION" "$BASE_PROJECTION_SHA" "$BASE_RUN_ROOT" \
  --shard "$SHARD_RAW" "$SHARD_RAW_SHA" "$SHARD_GATE" "$SHARD_GATE_SHA" \
    "$SHARD_PROJECTION" "$SHARD_PROJECTION_SHA" "$SHARD_RUN_ROOT" \
  --out /abs/fresh/capture-accounting.json
```

The separate local-provider consumer experiment has also passed the
official typecheck, native build, and five uncached native tests on
actual R1 caller evidence. It correctly refuses the actual missing
layer-body proof and creates no Rust output at this checkpoint.
That local-provider consumer and the subsequent special-origin producer
are separate pending work. The [original CLI pure conversion experiment](consumer/README.md)
has actually generated and compiled Rust for four original pure
functions: four Rust native tests / 91 synthetic inputs, including two
original-source Blood native tests / 46 same-input paired assertions
passed on an isolated exact verification slice. This is not an app
conversion claim.

The planner and accounting tools are experimental Python tooling, not the
normal Blood-native conversion entry. Synthetic tests are labelled as such.
They do not supply missing compiler proofs or emit Rust.

## R3b evidence continuation

See [R3b special origins](special-origins/README.md) for the later actual
321/321 independently accepted proof rows across the same 13-file
selection, the actual pure written-provider Rust and authored Blood/Rust
paired fixture, and the remaining explicit static scope. The R1 results
above are historical, not the new R3b claim.

## R4 exact-product and focused replay continuation

The [R4 focused static recipe](focused-replay/README.md) adds a separate
experimental exact-product envelope; ordinary file-mode reports remain
unchanged. The prior actual R4b native reader refused both tiny index
and product admission before Link, with empty stdout. The corrected
source joins the actual unique canonical binding/registry/site and
minted K2 DefId, rather than comparing the distinct ingest lineage
number, and verifies the live Form content. Exact causal predicate of
the older combined diagnostic was not independently observed.

The corrected 3,224-file source passed official load/check and actual
O2 selfbuild. An exact verified copy of old host-object cache leaves
was used, not an old DB or a verification bypass. The actual LLVM trace
compiled 22 tiles (20 O2), versus 294/273 O2 on the earlier,
different-source cold reader. This is not a controlled same-source
speedup measurement or an observed exact cache hit counter.

On the deliberately tiny two-product static provider fixture, actual
exact index (0.403 s), independent full raw Link/Calls and specialized
parent Parameters gate, and actual focused replay (0.407 s) all
succeeded. The separate independent replay gate verified the same two
prior checked payloads and equality of CheckedUnit, Body and DevRow
facet digests for both. It requested exactly four instance/projection
roots, did not observe a new whole Link, and observed the two host
closure-walk counters as zero. The first independent replay gate
refused that zero ledger; the later source-pinned revalidation
requires coherent zero or positive counters and retains all the
other exact gates. Zero is not a claim that no other work happened.
See [actual tiny static metrics](focused-replay/OBSERVED-TINY-STATIC-PROOF.json).
The portable fresh recipe is source-only; these metrics refer to the
separate actual guarded runs, not a claimed portable re-execution.

The same actual R4 reader then ran **ordinary** exact product selection
on 32 previously independently accepted original products from 13
source files against the complete original frozen projection. It
returned rc0/no guard in 131.700 s (30,454,394 raw bytes). Independent
provenance and content gates verified all 32 prior payloads and packed
suffixes, 516 selected source definition IDs and all 17,530 ordered
Link/Calls rows. See [actual ordinary exact32 metrics](focused-replay/OBSERVED-ORDINARY-EXACT32.json).
This is not a focused replay for 32, no new distinct semantic coverage
is promoted, and the prior 321 proved / 17,209 uncaptured accounting
is unchanged. No analyzed application was linked or executed.
The next bounded-index design would retain complete Link context
and only selected 32 or 256 raw facets and their actual parent
Parameter witnesses: 11 or 96 distinct parents according to the
prior observed graph. Those bounded index bytes/speed remain
unmeasured; do not capture every unselected body indiscriminately.

The separately supplied [independent portable verifier](focused-replay/verifier/README.md)
now provides the source/build/provenance and actual data gates missing
from the initial transport-only recipe above. Its 10-member manifest
and existing pinned decoder dependencies are checked independently.
Its actual historical raw data re-decode exactly matched both earlier
accepted index and replay receipts; 39 synthetic/source data controls
refused. This does not claim that a new portable wrapper execution
occurred. A fresh baseline requires a separately independently
accepted actual same-fixture prior semantic proof; it cannot bootstrap
new body semantics from transport, fixture names or invented receipts.
