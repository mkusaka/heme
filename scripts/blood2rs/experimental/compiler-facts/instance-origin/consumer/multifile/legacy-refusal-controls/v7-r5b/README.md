# Historical v7-r5b transient indexed-view refusal controls

This is the handoff of **eight actual historical native refusal cases**, not a replacement compiler, runtime, or new lowering rule. The portable mutation generator retains the original operation/ownership predicates and exact eight measured mutation bodies. It regenerates synthetic facts and compares bytes to historical SHA-256 pins. No mutated report is represented as actual compiler output.

- Original input: Switchblade v0.1.25 commit 2398cb866bc79787ecbebb255540b96c3591e1c4; checked Blood compiler c3b7430d145ebedb7248e0b92a86780d14c8c211 (v0.0.28). Exact R3b semantic reader, V26 Surface producer, and normalized input hashes are in historical-pins.json.
- Historical native consumer ELF SHA-256: 87f7fe01971bac7eda10832949174ad97e49989dc53cfabacf213a40930d099c. Rebuild the corresponding source with the repository's pinned source/patch instructions. A rebuilt ELF may differ in byte identity; the native runner requires an explicit trusted binary SHA and reports whether it matches the historical ELF. No binary is bundled.
- Actual generator, pristine and mutated reports, and eight historical native results were recovered and reverified. offline-verification.json distinguishes the newly repeated data-only comparison from historical native execution.

## Controls

| Scope | Mutation | Historical observation |
|---|---|---|
| Original switchblade.parse_cli | wrong-erased-path-representative | Contradictory holderless-loan erased-path representative refused at indexed-view site. |
| Original | conflicting-legacy-index-intrinsic | Direct source Place contradicts synthetic old buf_get authority; refused at the same site. |
| Synthetic app.parse_next | lent-view | Transient read no longer satisfies checked argument constraint. |
| Synthetic | incomplete-access | Required Access proof has facts_complete=false. |
| Synthetic | index-add-no-trap | Checked index addition loses its trapping semantics. |
| Synthetic | forwarded-failure | Exact two-error default has contradictory forwarded route. |
| Synthetic | invented-conflicting-tail-call-value | Invented typed call-value row contradicts the actual block-tail representation. |
| Synthetic | missing-final-tail-read-transfer | Required final owning scalar read transfer missing. |

Historical native results: eight normal exit 1, no signal or guard. The original whole root already refused at a **later** unsupported default in the pristine v7-r5b baseline. The two original controls require refusal at the earlier indexed site, not just a nonzero exit. The six synthetic controls require clean pristine audit and exact Rust generation, followed by no emitted Rust and the specific indexed-view/default refusal for each mutation.

## Self-contained data-only replay

Python 3.10+ is sufficient. The four small gzip files are exact retained normalized JSON/Surface of the synthetic authored fixture; no upstream application reports are bundled. Compressed hash, decompressed hash, and byte count are checked. The synthetic test retains the at_of helper from the pinned Blood std/parse_tests.blood (exact upstream source span and digest in fixture/source-plan.json).

From this directory, using a fresh isolated output parent:

```sh
TMP=$(mktemp -d)
python3 -B prepare_fixture_manifest.py --selected-source-only --out "$TMP/input"
python3 -B mutate.py --scope fixture --manifest "$TMP/input/manifest.json" --out "$TMP/mutations"
```

All six fixture report hashes must exactly equal the historical ones. This selected-source-only mode lacks a whole staged workspace; the native runner rejects it before starting a process. No compiler or source test is run.

The two original mutations need the pristine **15-file** native InputManifest and all unchanged co-inputs. See the shared original input preparation/provenance in the parent handoff directory. We record all ordered file/source/facts/Surface pins; the large original CLI15 reports and application source are not vendored:

```sh
python3 -B mutate.py --scope original \
  --manifest "$ORIGINAL_CLI15_MANIFEST" --out "$TMP/original-mutations"
```

The actual native InputManifest uses version 1; workspace_root, workspace_sha256, exporter_sha256, semantic_exporter_sha256, syntax_exporter_sha256; and ordered files entries with relative, source, facts, facts_sha256, syntax, syntax_sha256. Canonical absolute paths are newly relocated at runtime, so new manifest hashes differ from old location-dependent manifest hashes. Mutated **facts** bytes must match exactly; only the designated facts path/digest changes in each manifest.

## Full native replay (Linux x86-64)

Use the full pristine source projection, not the data-only slice. For the fixture, the included prior portable source recipe verifies 681 committed std .blood blobs and the four fixture source/manifests (685 files total), creates a separate local-only Git checkout and checks the workspace digest. The recipe does not run original tests or the compiler. Set BLOOD_CHECKOUT and EMITTER to absolute, canonical paths to separately verified inputs, with the consumer outside the output parent.

```sh
python3 -B fixture/prepare-fixture.py --blood-checkout "$BLOOD_CHECKOUT" \
  --prepare --out "$TMP/fixture-source"
python3 -B prepare_fixture_manifest.py --workspace "$TMP/fixture-source/workspace" \
  --out "$TMP/fixture-input"

python3 -B run_controls.py --scope fixture \
  --manifest "$TMP/fixture-input/manifest.json" \
  --emitter "$EMITTER" --emitter-sha256 "$EMITTER_SHA256" \
  --out "$TMP/fixture-native"
python3 -B run_controls.py --scope original \
  --manifest "$ORIGINAL_CLI15_MANIFEST" \
  --emitter "$EMITTER" --emitter-sha256 "$EMITTER_SHA256" \
  --out "$TMP/original-native"
```

The runner rechecks the **whole** source workspace and exact pristine positive output bytes; regenerates each mutation from pristine data rather than copying mutants; and invokes only the trusted native --audit/--manifest commands. The historical 1536 MiB address-space cap, single job, isolated HOME/TMPDIR, fresh outputs and bounded process/resource guards are retained. Missing inputs, signals, resource/arena traps, arbitrary exits, wrong diagnostics or no positive output are not passing refusals. Local raw commands/results/logs stay in the output directory, not this public package.

The optional native replay runner is provided for successor/CI integration; it was not newly executed against a native ELF during this handoff. No Rust compilation, original Blood test, host or application execution is claimed. The offline byte regeneration was actually executed for all eight. If intentional future lowering changes the scoped positive or diagnostic result, update pins using actual newly measured positive/negative native outputs, not accepting arbitrary refusals.
