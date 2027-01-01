# R3b special origin evidence and actual limited lowering

This is an additional opt-in static compiler evidence experiment on the same
fixed Blood v0.0.28 and original Switchblade v0.1.25 source. It is not the
normal converter and does not link, build, or execute the application.

## Actual source and build

The exact cumulative patch adds narrow written-layer operation, generated
derived operation, and lifted callback evidence **after** the unchanged R1
schema. It preserves the exact prior packed CheckedUnit prefix and the prior
ordinary proof. Actual Access ImplOps/dense written operation, generated
Form/Expand provenance and lifted parent/closure/Parameters witnesses are
retained with exact graph and ownership facts. No invented authored span for
a generated method or lifted closure. Every special row declares
`conversion_eligibility: proof_only`; effects and host reach are not erased.

- Blood pin: `c3b7430d145ebedb7248e0b92a86780d14c8c211`.
- Original Switchblade pin: `2398cb866bc79787ecbebb255540b96c3591e1c4`.
- Cumulative patch SHA-256
  `9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07`.
- Exact 3,223-file source manifest SHA-256
  `097edc46660b807b398cd1240d38b972e11c57d1216cdcf2dca83f95a52e0cb8`.
- Official isolated load/check rc0, diagnostic count 0. Actual O2 selfbuild
  succeeded with 294 LLVM tiles (273 O2), source unchanged.
- Actual ELF SHA-256
  `164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af`.

The five exact added compiler-internal synthetic regression tests also
actually executed via the official stock native engine, 5/5 uncached
passed. The stricter pure-tier-only postgate retained a distinct refusal
for the one actual `RunDependent` tier (native memory/VM-step category),
with the other four actually Pure/TargetPure. No analyzed application
test or host application was executed. The source-only branch CI does
not rerun these compiler tests. The separate independent actual
artifact controls (75 real-data-positive/tamper checks, not 75 new
compiler runs) passed, and the final portable validators reproduced
the prior accepted full and expanded data receipts.

## Actual fixed original entry and first expansion (not conversion)

The R3b reader ran separately on the two previous exact R1 file selections,
same frozen 2,267 original/staged source files and locked provider cache,
fresh isolated DB/cache, four compiler workers/threads, 4,608 MiB address
space cap, 750 s wall guard. Compiler rc0, no guard. The output schema
changes, so these are observations, not like-for-like speedup claims.

| Actual selected scope | Compiler wall | Producer / independently accepted |
|---|---:|---:|
| Original entry 5 files | 113.917 s | 78 / 78 |
| Exact first expansion 8 files | 133.291 s | 243 / 243 |

The original narrow Rev3 oracle refused both new schemas; its actual refusal
is retained. All original R1 request/Link identities and prior CheckedUnit
prefixes were retained. The independently checked original ordinary
Instance/Plain payloads remained exact.

On the first scope, the initial independent special proof gate accepted
77/78. It preserved the Lifted blank-key refusal. A separate source-backed
revalidation recovered only that actual row: pinned
`compiler/link/instances.blood` defines `CanonInstKey.is_plain` by empty
op/types/defs/args/impls/bounds, deliberately ignoring the subject. The
actual Lifted subject, distinct request memo, actual parent unit, closure
ordinal, nested CFG and raw parent Parameters/request were separately
recomputed without relabeling the origin as ordinary Plain. The final
full proof receipt SHA-256 is
`1f09a2a0dffbed1d4cbaa05620aab8b23b8642e8dfcb2770998d03f482df9d63`.

The new full original actual raw SHA-256 is
`776793f21f76d0126bb8ea3c05b79094ee31d747151ff07150bbf87939207ed8`.
The recovered layer operation proofs include the *actual effectful*
`switchblade.IdxDirGuardOs` and `switchblade.PluginEntropyLive`
(host reach bits 8192 and 1024 respectively); they are **not** pure
Rust lowering certificates. The generated `ui.Eq_for_ImeCursor` and
the lifted specialization of `switchblade.SearchIndex.apply_delta_tsv_filtered`
are separately identified.

The first expansion had 54 prior unresolved actual op captures. The
new actual raw SHA-256 is
`d697f48efd707a04d400953691aea674155c7a97f73e05d1338aded9400be3de`.
Its separate independent acceptance receipt SHA-256 is
`b677fbe06bd7ead6c0da17c62f06098655d9a32280a3063d5c6e1be0488e6e1c`.
All 54 actual generated op rows independently checked exact raw
Form/Generated/Access/CFG/Facts and source attachment, no synthesized
method spans. Independent full actual ordered 17,530 Link/Calls
inventory parity holds for both scopes. The prior Plain variant-drop
revalidation remains a separate receipt with original null parents.

The actual separate merge (`../merge_r3b_capture.py`) obtained:

- 321 distinct selected products / 13 files / 516 selected definition IDs.
- 134 independently checked Instance, 129 Plain.
- 55 derived op, 2 written layer op, 1 lifted callback (all proof-only).
- 0 selected but not independently checked; **17,209 not yet captured**.
- Total actual static Link inventory 17,530 products, identical in both
  captures. No inferred unused rows and no runtime coverage or Rust
  conversion percentage.

The final actual accounting receipt SHA-256 is
`b66a29faee9d0d55d6dc7f773b449cacee6e73e55bc877497ef55ec1b0ddc53a`.

## Reproduce the source/build and actual bounded static query

Use the same previously published recipe with the exact new patch and
manifest, a fresh separate source and build root, official pinned Blood,
Clang 19 and libLLVM19.1. Do not reuse the prior R1 query store.

```sh
python3 ../prepare-origin-candidate-source.py --blood-checkout "$BLOOD_SRC" \
  --out "$R3B_SRC" --patch "$PWD/compiler-origin-proof-r3b.patch" \
  --patch-sha 9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07 \
  --manifest "$PWD/origin-proof-r3b-source-manifest.json" \
  --manifest-sha 097edc46660b807b398cd1240d38b972e11c57d1216cdcf2dca83f95a52e0cb8
```

Supply the new exact source/manifest/patch to
`../run-origin-o2-selfbuild.sh` (see parent README); use
`B2R_SOURCE_COUNT=3223`, new reviewed output root, explicit opt-in,
and the same `plan`, `prepare`, `load`, `check`, `build` path.
Use the actual new reader digest from the resulting verified build.
The separate actual verifier sources are in
[verifier/README-r3b.md](verifier/README-r3b.md). Run them with the
unchanged R1 verifier/variant-drop dependencies on PYTHONPATH:
`PYTHONPATH="$ORIGIN/verifier:$ORIGIN/variant-drop"`, from the
`special-origins/verifier` directory. See their explicit actual
source/build/raw/receipt arguments with --help. The original refusal
and separate Lifted correction are distinct commands/receipts.
Then repeat the existing reviewed full-entry and exact first expansion
projection with `../../instance-perf/profile_static_instance.py`,
four jobs/threads, fresh cache/DB, same limits and actual independent
special proof gate. A historical validator refusal is not a compiler
failure and must not be erased. The private actual receipts, generated
outputs, and binaries are not committed here.

```sh
# Separate actual accounting after independently accepted receipts.
python3 ../merge_r3b_capture.py \
  --base "$BASE_RAW" "$BASE_RAW_SHA" "$BASE_GATE" "$BASE_GATE_SHA" \
    "$BASE_PROJECTION" "$BASE_PROJECTION_SHA" "$BASE_RUN_ROOT" \
  --shard "$SHARD_RAW" "$SHARD_RAW_SHA" "$SHARD_GATE" "$SHARD_GATE_SHA" \
    "$SHARD_PROJECTION" "$SHARD_PROJECTION_SHA" "$SHARD_RUN_ROOT" \
  --out /abs/fresh/r3b-accounting.json
```

## Actual lowering milestone and remaining scope

A separate [local-provider v5 experiment](../consumer/local-provide/LOCAL_PROVIDE_V5_REPRODUCTION.md)
uses the actual R3b checked graph and exact source/normal caller evidence
for one **stateless, parameterless scalar written** lexical layer.
It actually emitted unedited safe Rust, retained the exact root
prefix when adding one authored fixture test, and executed both the
original Blood native and generated Rust native authored test 1/1,
uncached, pure, no process/host/app. A 462-product global Link report
was not confused with the exact two-product root direct-call cone:
all global identities/Calls were independently checked, the other 460
are not claimed unused. The prior stricter two-global-row v4 refusal
was retained before a narrow v5 root-cone gate.

The next [nested local-provider v6 experiment](../consumer/local-provide/LOCAL_PROVIDE_V6_REPRODUCTION.md)
actually checked the three stateless scalar providers and the root
(4/4), including six exact per-occurrence provider bindings, nested
Count shadowing/restoration, and unchanged outer Stable service.
The official native emitter was checked and built (478 definitions,
zero diagnostics), and the unedited generated Rust preserved the
actual copy ownership and checked trapping arithmetic. It refused
all ten deliberately mutated actual reports without writing Rust.
The original authored pure Blood fixture (scalar result 172717) and
generated authored Rust each ran and passed 1/1, uncached original,
no process or host; the 464 global Link rows are not the four-product
root cone. v5's actual nested refusal and prior v6 first type-check
diagnostics remain historical observations.

This does not unblock the original effectful/bundle/FFI entry
automatically. The original main's actual 12 Provide scopes, 8
exported ProvideCheck rows, and missing provider contracts remain
a wider problem. The prior exact
four-bounded-group source plan identified 26 local files and one separate
locked crypto source location (not yet selectable as a local source).

For the remaining 17,209 static products, avoid blindly collecting a
raw whole-app log or repeatedly running the same full Link close.
The next experimental direction is reviewed exact product request
capture (including locked sources through the admitted provider cache)
and focused replay against a prior *complete* actual Link and parameter
fence, with tiny actual same-capture parity and bounded measured
32/256-product scope before expansion. This is not an implemented
verified speedup or claimed new coverage at this checkpoint.
