# Historical v5 static-text proof refusal controls

This package recovers the original 16 synthetic mutations of the exact
compiler-owned `switchblade.CLI_USAGE` facts. It is separate from the later
15 streaming-import performance controls. `historical-expected.json` records
every original mutated-facts hash and actual recorded exit/stdout/stderr,
including the original v5 false acceptance and the corrected v5-r2 rejection
of the **same** `wrong_access_complete` payload. The original facts and
Surface are the shared decoded fixture bytes documented in `../fixtures/README.md`.

Run the offline check from this directory:

```sh
python3 -B generate_v5_controls.py verify-data
python3 -B -m unittest -v test_generate_v5_controls
```

These verify fixture identity and byte-for-byte reconstruction of all 16
mutations. They do not run Blood, prove current native rejection, or count
as new compiler evidence. The historical actual v5-r2 run refused all 16.

## Reconstruct the two historical consumers

Use the existing pinned corrected v5-r2 source/build recipe from the main
multifile static-text-constant guide. `source-pins.json` records its exact
seven source postimages and the original v5 postimages. From a separate
pristine copy of the exact corrected v5-r2 source, apply
`historical-v5-from-v5-r2.patch` using `git apply --check` then `git apply`,
and verify every old postimage hash, including the six unchanged files.
Alternatively use the original `historical-v5-from-common-preimage.patch`
on the exact seven common preimages; do not apply it straight to unrelated
stock source. Never overwrite the corrected source or use a newer consumer
for the original-v5 false-acceptance control. Build each isolated source with
the same pinned official Blood/LLVM/Clang/mold and fresh private caches as the
existing source-build recipe. Record actual source/build and ELF receipts.
The archived historical ELF hashes are identities of earlier builds, not a
claim that every fresh build produces identical ELF bytes.

## Prepare and replay the actual CLI tests

Restore the original pinned public Switchblade workspace, with the exact
Blood std projection and lock/package identity from the existing original
workspace reproduction recipe. Its native workspace digest must be
`913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e`.
Use separate fresh output paths outside that workspace:

```sh
python3 -B generate_v5_controls.py prepare --workspace "$WORKSPACE" --out "$OUT"
# Both positive controls must first produce the historical generated Rust SHA.
"$V5" --manifest "$OUT/original/manifest.json" "$OUT/positive-v5.rs" switchblade.CLI_USAGE
"$V5R2" --manifest "$OUT/original/manifest.json" "$OUT/positive-v5r2.rs" switchblade.CLI_USAGE
# Same exact fresh mutation manifest and facts; only consumer changes.
"$V5" --manifest "$OUT/wrong_access_complete/manifest.json" "$OUT/old-wrong.rs" switchblade.CLI_USAGE
"$V5R2" --manifest "$OUT/wrong_access_complete/manifest.json" "$OUT/new-wrong.rs" switchblade.CLI_USAGE
```

The old consumer must actually exit zero and generate the recorded SHA
`ea99be3f18ceb9eef5dfcecd0218448198710a38d53539ba70a75121d3edce4f` for
both original and bad input; the corrected consumer must exit 1 without
writing `new-wrong.rs`, with the exact recorded stderr/stdout hashes. This
paired false-acceptance control makes a nonfunctional rejection-only test
insufficient. For each of the other 15 generated manifests invoke the
corrected consumer using the same root and a unique output path; compare
ordinary exit code, stdout/stderr SHA and absence of Rust to every row in
`historical-expected.json`. Do not count resource guards or signals as
expected rejection. Run from the original workspace, offline, one job and
thread, under the existing bounded `instance-perf/profile_static_instance.py`
resource guard (historical AS1024 MiB, 90 seconds, start RAM6656/stop5632 MiB,
disk6144/5120 MiB). No generated program or host/application needs to run.
Absolute paths are generated locally into the manifest, not committed.

The portable generator was verified offline against the exact historical
inputs. New native re-execution is not asserted by this source-only package.
