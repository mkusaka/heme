# R4b focused instance capture/replay experiment: admission correction (checked source)

**Status:** this exact admission-correction source passed official type/Access check (zero diagnostics) and an actual optimized dev native build. A separate guarded private static run on the exact synthetic two-product fixture passed independent index and same-capture replay verification, preserving the prior Plain function and written-layer proof. The portable reproduction wrapper shipped here has only been source/input/syntax checked; it has not been executed for these receipts. Do not treat this tiny static experiment as successful whole-app Rust conversion, a general speedup, or runtime/host support. The earlier candidate that passed build actually refused both exact index and products admission (rc1, empty stdout, no witness); source review established that K2 minted DefId and legacy source BindKey lineage are distinct coordinates. The new gate joins the exact canonical binding, source registry/site, source digest, requested DefId and live evaluated form content. The earlier generic refusal did not identify a specific failing subpredicate.

### Actual observed tiny proof (not a full-app run)

- Exact source/output identities: see `OBSERVED-TINY-STATIC-PROOF.json`; actual ELF hash is a result, not a portable prebuild promise.
- Static index: two products, one specialized, one actual parent request. Actual exit 0, independently verified Link/Calls and preserved prior proof rows.
- Static focused replay: exact same-capture, four selected roots (two Instance plus two projection products); both prior proof payloads and actual .CheckedUnit/.Body/.DevRow hash equal on both rows. No new semantic body proof promoted. Whole Link ready facet not observed in this focused scope; no claim it never computed historical work. Host closure-walk counters 0/0 are actual observations, not proof of no Instance solver work. The initial independent replay validator refused because it required positive close reads; source-backed separate revalidation accepted the unchanged raw result after pinning the exact host-close counter source. The initial refusal is retained. Independent full raw reconstruction is limited to supported packed fields; opaque full body/projection/raw base areas are hash-correlated, not reconstructed.
- Actual wall for this tiny static index/replay was 0.4032s/0.4066s, no speed benefit asserted. No analyzed user app or host service executed or linked.
- Separately observed compiler selfbuild reuse: old cold revision built 294 native tiles (libLLVM 715.507s), new corrected revision with independent exact host-object seed built 22 tiles (61.406s), last sampled whole compiler elapsed 20:44 vs 10:17. Same opt knobs, different source revisions. Exact host-hit counter was not recorded; retained/new cache leaves and actual native compile traces are evidence, not a controlled same-source cold/warm benchmark. The portable recipe below uses fresh cache; it does not automatically seed a prior compiler cache.

The checked source, exact input fixture and guarded wrapper are supplied. Actual raw compiler transcripts, ELF, private paths, prior dataset and private proof files are not bundled. Each portable run requires its own independent proof verifier/receipt rather than trusting these observations.

The existing `--instances` file-mode report remains unchanged. The experimental modes are static compiler queries. They do not build, link, launch, or exercise the analyzed application, OS services, or FFI.

## Reviewed inputs

- Blood source: v0.0.28, commit `c3b7430d145ebedb7248e0b92a86780d14c8c211`
- Compiler candidate: exact 3,224 reduced-workspace source files with cumulative 28-path patch
  - `compiler-v24-instance-r4b-admission-r4.patch`: SHA256 `75abd518bb1f54d343ee9c707a00a54f62b82a324dbc7c239346310ca5c668b2`
  - `r4b-admission-r4-full-source-manifest.json`: SHA256 `c5cda0333054112ee11f4b35fdaccb683c9c69ec2f7738133ccd2d67425e314e`
- Portable prepared-source helper: `prepare-origin-candidate-source.py`, SHA256 `b96ef638736e734dfbb269a269d6bfab973465b599d25d229512ab384e37389d`
- Portable guarded compiler build helper: `run-origin-o2-selfbuild.sh`, SHA256 `95dcd6980ff4023720be418775f0eb01292997ec19865dc1de62093cf758b18d`
- Official Linux x86_64 stock Blood binary SHA256 `988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10`
- Clang 19.1.7 SHA256 `0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a`
- LLVM 19.1 library SHA256 `3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a`

Use the actual official tool binaries, exact local clean Blood checkout, and reviewed helpers. The source helper reads Git archive from the fixed commit rather than a mutable worktree. It creates a fresh reduced workspace outside any Git checkout, applies the cumulative patch, and checks every source member's SHA256. It never fetches or pushes. Do not substitute another toolchain to get a passing result.

## 1. Reconstruct and build the static reader

Set canonical absolute paths: `BLOOD_SOURCE` (fixed clean official source checkout), `EXPERIMENT` (reviewed patch/helper directory), `WORKSPACE_PARENT` (existing private directory outside Git checkouts), `STOCK_BLOOD`, `CLANG19`, and `LLVM19`. The source and output destinations below must not exist yet.

```sh
export B2R_BASE="$WORKSPACE_PARENT/r4b-prepared-source"
export B2R_OUT="$WORKSPACE_PARENT/r4b-build"
export B2R_PATCH="$EXPERIMENT/compiler-v24-instance-r4b-admission-r4.patch"
export B2R_MANIFEST="$EXPERIMENT/r4b-admission-r4-full-source-manifest.json"
export B2R_PATCH_SHA=75abd518bb1f54d343ee9c707a00a54f62b82a324dbc7c239346310ca5c668b2
export B2R_MANIFEST_SHA=c5cda0333054112ee11f4b35fdaccb683c9c69ec2f7738133ccd2d67425e314e
export B2R_SOURCE_COUNT=3224
export B2R_STOCK_BLOOD="$STOCK_BLOOD"
export B2R_LLVM="$LLVM19"
export CC="$CLANG19"
export BLOOD_ROOT="$BLOOD_SOURCE"
export B2R_SYMBOLS=0

python3 -B "$EXPERIMENT/prepare-origin-candidate-source.py" \
  --blood-checkout "$BLOOD_SOURCE" --out "$B2R_BASE" \
  --patch "$B2R_PATCH" --manifest "$B2R_MANIFEST" \
  --patch-sha "$B2R_PATCH_SHA" --manifest-sha "$B2R_MANIFEST_SHA"

bash "$EXPERIMENT/run-origin-o2-selfbuild.sh" plan

# Explicit opt-in after reviewing the exact input pins and the resource bounds.
export B2R_APPROVED_BUILD=exact-origin-proof-o2
bash "$EXPERIMENT/run-origin-o2-selfbuild.sh" prepare
bash "$EXPERIMENT/run-origin-o2-selfbuild.sh" load
bash "$EXPERIMENT/run-origin-o2-selfbuild.sh" check
bash "$EXPERIMENT/run-origin-o2-selfbuild.sh" build
```

The helper uses a private source copy with an empty local Git root, separate DB and caches, offline J1, official `--dev --opt 2 --lto off --pgo off` semantics, 8 GiB RAM/disk opening guards, 3.25 GiB RAM/4 GiB disk stop guards and a 6,600,000 KiB address-space cap. Keep all command, exit, guard, source and tool hashes. The reader ELF is a result, not a predetermined digest before a completed build. Stop on a refusal or guard; don't retry by lowering the guards or claim a partial result as proof.

## 2. Minimal deliberately synthetic provider fixture

Create a private, clean local Git checkout in a fresh separate directory with only the following two files. They have no platform dependencies, no external package cache and no host behavior; the experiment requires static analysis only.

`package.blood` (SHA256 `35ee785f95ad9e54f357079080c7207d0a24862049a7b0084c9a14220f112041`, trailing newline):

```blood
Package { name: "app", version: "0.1.0" }
```

`provide.blood` (SHA256 `7164d0d56d8106dd1505b5a43f961eb5a66379516889d91c9f285c0363686066`, trailing newline):

```blood
namespace app;

pub service Counter { fn get() -> u64 }
pub layer One: Counter { fn get() -> u64 { 1u64 } }

pub fn main() -> u64 {
    provide { One } { Counter.get() }
}
```

The **fixture shape** is a plain entry calling a written scalar provider. The previous independent small proof established these two actual classes on this exact input in the old file-mode query. That is not a new focused proof. Reproduce the baseline locally with a new DB, collect raw `--instances app.main provide.blood` output and validate the real two linked products and the actual body/owner/Calls/CFG/Facts independently. Record the actual tool, source, raw result and receipt hashes. Never make a baseline receipt merely from the expected function names.

Use isolated HOME, cache, package cache, temp and previously nonexistent DBs per phase, `BLOOD_OFFLINE=1`, `BLOOD_STD_STORE=0`, `BLOOD_TOOLCHAIN=local`, `BLOOD_TOOLCHAIN_AUTO=0`, `BLOOD_JOBS=1`, `BLOOD_THREADS=1`, `BLOOD_QUERY_CACHE_MB=128`. Apply equivalent or stricter per-process resource guards. Check complete source and locked/package cache bytes before and after every actual invocation.

## 3. Static exact product index

The input request must be generated from the actual independently accepted baseline Link report with exact entry name/DefId, target, source file SHA256/length, all selected DefId+specialization keys, exact InstanceBody memo, actual separate linked UnitId kind/hash, and independent baseline receipt and workspace pins. Use canonical JSON field order required by the wire. Select both actual fixture products; do not reconstruct specialization/memo from caller strings.

```sh
"$READER" "$FIXTURE" "$FRESH_INDEX_DB" --instance-index app.main "$EXACT_REQUEST"
```

The complete JSONL result consists of a report envelope, actual root LinkInputs and semantic-parameter metadata, each product's actual `.CheckedUnit`, `.Body` and projection digest/typed identity, actual parent `.Calls` and raw `.Parameters` with each exact child request link, and a complete footer. In this first opt-in mode, index materialization is whole-Link; it is deliberately used only for a tiny case first. A nonzero exit, guard hit, missing footer, duplicate/missing/extra product, or source mismatch refuses the entire result.

The independent index gate must decode and check actual LinkInputs/DevRow/Calls/Parameters Pack bytes, actual instance key/memo, proof retention boundaries, source/target/entry/ELF/build identity, exact parent child keys, all previous body/CFG/Facts proof equivalence, and the raw command/run/source receipts. Do not accept a self-consistent JSON shape as an actual compiler query. The accepted gate receipt is a separate input for replay.

## 4. Focused replay

Construct the replay request from the independent actual index receipt and the same two exact selected product keys; replace the request's baseline receipt pin with the accepted index gate hash. The witness carries the actual observed prior LinkInputs, requested DevRows, their exact body/Calls/CheckedUnit hashes, and the entire actual selected parents' raw Calls/Parameters frames. Use the reviewed focused replay input helper with independently validated input pins. The helper's shape validation is not the independent semantic gate.

```sh
"$READER" "$FIXTURE" "$FRESH_REPLAY_DB" --instance-replay app.main "$REPLAY_REQUEST" "$ACTUAL_REPLAY_WITNESS"
```

Run a separate independent replay verifier. Same-capture results require exact selected body, checked-body, projection, Calls and original prefix identity and all actual previous body/CFG/Facts proof rows. A ready full-root LinkInputs facet on the focused run refuses. Mere absence of such a ready facet is not a historical proof that the root was never scheduled or that zero CPU was spent on related linking work. Measure complete wall time, actual close ledger and resource/transport costs only after correctness. Report any unsupported proof class or output refusal explicitly.

A larger 32/256-product experiment should follow successful tiny validation, with a separate bounded-index wire that keeps the actual complete Link context while materializing raw bodies/parent requests only for explicitly requested products and required exact parents. Do not imply that unselected bodies or parent parameters were verified, and do not change existing full-index acceptance to silently allow partial reports.

No branch publication or merge is implied by this source plan. The actual runtime proof and regression receipts must be reviewed before publication. This experiment never establishes whole-application Rust conversion on its own.

## 5. Neutral portable guarded tiny runner (source-only candidate)

The supplied `run-focused-provider-portable.py` materializes the exact two synthetic source files into a fresh Git root for each phase and checks the complete source, Git metadata, package-cache, tool and actual build receipts before/after. It pins this exact candidate patch and source manifest, but obtains the reader hash from the locally verified actual ELF. Its `plan` mode does not build or launch anything.

```sh
python3 -B "$EXPERIMENT/run-focused-provider-portable.py" plan

# After a complete actual source/build receipt; use the reviewed actual reader SHA.
export READER_SHA='<actual-verified-elf-sha256>'
B2R_PORTABLE_FOCUSED_GO="approved-baseline-$READER_SHA" \
  python3 -B "$EXPERIMENT/run-focused-provider-portable.py" baseline \
    --build-dir "$B2R_OUT" --reader-sha256 "$READER_SHA" \
    --blood-source "$BLOOD_SOURCE" --out "$BASELINE_OUT"
```

All output directories must be fresh, canonical, and outside any Git worktree or input. The runner emits `command.json`, `run.json`, raw `raw.jsonl`, stderr, guard progress and actual hash pins. A successful transport result is not an independent semantic proof. The independent baseline validator must furnish a separate actual receipt with schema `blood2rs-focused-provider-baseline-proof-v1`, accepted actual compiler exit, null guard, no host/native-link behavior, exact source/workspace/reader/patch/manifest/command/run/raw hashes and product count two. It must independently verify actual Link rows, complete Calls Pack hashes, both selected body/CFG/Facts proofs and source/tool provenance. Required affirmative evidence field names are:

- `accepted`, `all_actual_link_rows_verified`, `all_calls_pack_sha_recomputed`, `all_selected_storage_body_proofs_verified`, `actual_source_and_tool_pins_verified`
- `actual_compiler_exit`, `guard`, `host_executed`, `native_linked`, `products`
- `raw_sha256`, `command_sha256`, `run_receipt_sha256`, `workspace_sha256`, `reader_sha256`, `adapter_patch_sha256`, `source_manifest_sha256`

Never manufacture this receipt from the expected fixture. This checked-source package provides the transport runner, not an independent actual baseline implementation or an accepted proof result. Without the separately accepted proof, subsequent index/replay must refuse.

```sh
# BASE_*_SHA are hashes from the actual verified baseline output and independent gate.
B2R_PORTABLE_FOCUSED_GO="approved-index-$READER_SHA" \
  python3 -B "$EXPERIMENT/run-focused-provider-portable.py" index \
    --build-dir "$B2R_OUT" --reader-sha256 "$READER_SHA" \
    --blood-source "$BLOOD_SOURCE" --out "$INDEX_OUT" \
    --prior-dir "$BASELINE_OUT" --prior-gate "$BASE_GATE" \
    --prior-command-sha256 "$BASE_COMMAND_SHA" --prior-run-sha256 "$BASE_RUN_SHA" \
    --prior-raw-sha256 "$BASE_RAW_SHA" --prior-gate-sha256 "$BASE_GATE_SHA"

# INDEX_*_SHA are actual independent index-verifier receipt pins.
B2R_PORTABLE_FOCUSED_GO="approved-replay-$READER_SHA" \
  python3 -B "$EXPERIMENT/run-focused-provider-portable.py" replay \
    --build-dir "$B2R_OUT" --reader-sha256 "$READER_SHA" \
    --blood-source "$BLOOD_SOURCE" --out "$REPLAY_OUT" \
    --prior-dir "$INDEX_OUT" --prior-gate "$INDEX_GATE" \
    --prior-command-sha256 "$INDEX_COMMAND_SHA" --prior-run-sha256 "$INDEX_RUN_SHA" \
    --prior-raw-sha256 "$INDEX_RAW_SHA" --prior-gate-sha256 "$INDEX_GATE_SHA"
```

The accepted index gate schema is `blood2rs-focused-index-proof-v1`; see the reviewed witness helper for exact required evidence fields. It is never created by the runner. A new replay witness is emitted only from this separately accepted actual index. Independently verify replay's actual body/CFG/Facts equality afterward. This portable source package includes only path-neutral observed proof metadata and reviewed source, not raw Link/Parameters/body output, ELF, private execution paths, or pre-asserted portable runtime success.
