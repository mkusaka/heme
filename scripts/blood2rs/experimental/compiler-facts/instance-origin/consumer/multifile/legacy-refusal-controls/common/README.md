# Exact original CLI workspace and 15-file context

This is an input preparation helper, not a compiler and not a new
independent proof. The exact old normalized reports have now been
recovered. The 15-file set is large and is deliberately not committed to
Git; use the separately delivered data-only archive or reproduce the
reports from the exact public source and producer pins below.

## 1. Stage the public source projection (Python 3.11+)

Use local Git repositories containing the immutable commits of
[Switchblade v0.1.25](https://github.com/anomalyco/switchblade/tree/2398cb866bc79787ecbebb255540b96c3591e1c4)
and [Blood 0.0.28](https://github.com/anomalyco/blood/tree/c3b7430d145ebedb7248e0b92a86780d14c8c211).
The preparation helper uses immutable Git **blob** bytes, not a possibly
edited checkout. It verifies all 1,586 original repository files and
681 exact std source blobs, with exactly the historically documented
workspace manifest projection. It checks the 2,267-file SHA map and the
1,646-file native .blood/package.lock digest; it executes no project code.

```sh
python3 -B common/prepare_original.py workspace \
  --switchblade-repo "$SWITCHBLADE_REPO" --blood-repo "$BLOOD_REPO" \
  --out "$WORKSPACE"
python3 -B common/prepare_original.py manifest \
  --workspace "$WORKSPACE" --scope cli-usage --out "$USAGE_INPUT"
```

Use fresh paths outside the source tree. The last command uses the
bundled pristine shared CLI facts/Surface. The v5 mutation generator
also makes its own singleton original and mutated manifests using that
same verified workspace. The original native workspace SHA is
`913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e`.

## 2. Obtain the complete 15 original report inputs

Use the delivered separate data-only ZIP's `reports/` folder, or
recreate the four exact historical raw groups with the already published
[instance-performance workspace/provider preparation](../../../../../instance-perf/README.md)
and [exact R3b producer source/build](../../../../special-origins/README.md).
The original producer may be reconstructed but must be independently
authenticated; do not replace its SHA to accept unrelated reports.
The full originally locked provider cache is needed for a fresh compiler
capture. This archive does not distribute external package caches.

The four original selections and exact raw SHA-256s are in
`cli15-pins.json:raw_groups`, in actual requested order. Use the real
R3b executable with `--batch`, fresh DB per group, offline/private
workspace and cache, pinned toolchain and original bounds per the existing
guide. For each group, the historical invocation shape is:

```sh
"$R3B" "$WORKSPACE" "$FRESH_DB" --batch FILE_1 FILE_2 ... > "$RAW_DIR/GROUP_NAME.jsonl"
# V26: separate exact Surface executable, not the R3b raw syntax row:
"$V26" "$WORKSPACE/RELATIVE_FILE" RELATIVE_FILE > "$SURFACE_DIR/file-NN/syntax.json"
```

Use the file paths/order and `file-NN` values from the pins (no glob or
root inference). The recorded semantic exporter is
`164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af`;
V26 Surface exporter
`bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b`.
Run fresh captures under the existing pinned guards and require exact
ordinary success. The helper will refuse changed bytes: if a fresh build or
query changes the evidence, first establish new independent provenance
rather than edit old hashes. This new source-only helper does not itself
run the producer or the consumer.

```sh
python3 -B common/prepare_original.py normalize \
  --raw-dir "$RAW_DIR" --surface-dir "$SURFACE_DIR" --out "$REPORTS"
# Or use already recovered exact reports:
python3 -B common/prepare_original.py check-reports --reports "$REPORTS"
python3 -B common/prepare_original.py manifest \
  --workspace "$WORKSPACE" --scope cli15 --reports "$REPORTS" --out "$CLI15_INPUT"
```

Actual offline replay of the four preserved raw groups reproduced all 15
normalized reports and V26 input files byte-for-byte. The normalizer admits
only the four exact original raw JSONL groups and
their exact requested records; its only inserted fields are the historical
workspace, semantic-exporter and adapter hashes, preserving the exact
original serializer and all normalized SHA-256s. It also requires the exact
separate V26 Surface bytes. The new manifest has fresh absolute paths; its
SHA is not the historical manifest SHA. All source/facts/Surface bytes and
the full workspace identity remain pinned. No original report is edited.

For runtime replay, use the exact source snapshot and actual guarded
native command documented in each suite. The positive scope must still
succeed or reach the recorded later diagnostic; an input/hash/manifest
failure does not count as the intended negative result.
