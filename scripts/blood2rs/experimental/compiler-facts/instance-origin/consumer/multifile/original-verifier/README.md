# Independent original multi-file comparison (development verification only)

This optional proof replay is for exact pinned v0.1.25 original source, not
a whole-application converter, runtime substitute, or ordinary translation
step. The original fixture is reconstructed from committed source and the
pinned Blood std; only unrelated bytes are replaced by spaces with LF/CR
and selected declaration byte coordinates unchanged. Separate authored
comparisons test 16 card inputs and 110 view-mode inputs (236 assertions in
two actual source tests). The upstream test corpus is not modified.

Pinned toolchain: Blood source c3b7430d145ebedb7248e0b92a86780d14c8c211,
Switchblade source 2398cb866bc79787ecbebb255540b96c3591e1c4,
R3b O2 reader SHA in actual-metrics.json. Prepare source with the parent directory
../prepare_multifile_blood_source.py and its case manifests when placed at
consumer/multifile/original-verifier/.
The exact source plan and source-inspection receipt here are path-neutral.
No archive/raw report, binary, original app source, host invocation,
credential or execution environment data are shipped. All source/reader
inputs and earlier proof receipts must be separately provided. This is
not a new claim that these historical raw reports can be recreated on
another machine with the same timing/path-dependent receipt hashes.

## Commands

Use absolute canonical paths for every input. Set `PYTHONPATH` to this
directory. The exact runner accepts an explicit toolchain root; its
relative dev-tool layout and SHA-256 pins are in PINS. Supply the actual
reader as an explicit canonical absolute --reader path, separate from
the dev-tool root. All process paths,
private HOME/cache/DB, and argv checked. It does not download tools.
Inspect the source-only plan first and reconstruct the same 688 source
files. The source review independently reads committed blobs and verifies
the actual prior V26 syntax inputs and explicit case data:

```sh
python3 -B verify_multifile_source.py \
  --prepared "$source_plan" --prepared-sha "$source_plan_sha" \
  --root "$source_workspace" --switchblade "$switchblade_source" \
  --blood "$blood_source" --git "$git_binary" --git-sha "$git_sha" \
  --control-surface "$original_control_surface" --control-surface-sha "$control_sha" \
  --cli-surface "$original_cli_surface" --cli-surface-sha "$cli_sha" \
  --card-cases "$card_cases" --card-cases-sha "$card_cases_sha" \
  --view-cases "$view_cases" --view-cases-sha "$view_cases_sha" \
  --out "$new_source_review"
```

The earlier actual reader request selected five files and refused the
first type-only file (no semantic bodies, exit 1, stdout empty). Its
receipt is retained, never upgraded. The second actual request selected
only three function-bearing files while leaving every dependency in the
identical checked source workspace. Run these only in a dedicated
offline development context where exact tooling and source selection
are authorized, not on a host/application entry point. The explicit
scope marker is a runner preflight, not a substitute for authorization.
The facts phase does selection-only test listing and normal batch
extraction. It never executes selected test bodies.

```sh
# The reviewed source receipt SHA must be exact:
# e747b8ac477c0cea5e19512474d5ff9375105c22038651b7c93a4d2c693117ad
B2R_MULTIFILE_ACTUAL_GO="approved-facts-$source_review_sha" \
python3 -B run_multifile_actual_r2.py facts --root "$tool_root" --reader "$reader" \
  --original "$source_workspace" --prepared "$source_plan" \
  --source-proof "$source_review" --out "$fresh_run"
```

`verify_multifile_actual_r3.py --help` lists all explicit input arguments
for the **historical actual data replay**, including the exact original
five-file refusal and previous independently checked R3b source/derived
proofs. The verifier uses unchanged exact expected raw digests and
checks the same successful run command/receipts with a pinned sibling
validator source loader (replacing the original archive-dependent
loader). Supply the exact historical --runner source, --runner-sha, and --reader
absolute paths (the original isolated runner source is not shipped here).
The read-only verifier accepts only the pinned historical runner hash or
its own exact current module, does not execute that input, and computes
the expected historical argv/tool paths from explicit arguments; it
never alters historical raw receipts. Run receipt paths and runner digests
must still match actual observed values. If historical evidence isn't available, do not claim
replayed equivalence or manufacture an accepted receipt. A successful
fresh extraction alone is not execution authority. The original native
comparison was performed only after this strict independent static gate
accepted the actual source IDs. The guarded native runner independently
checks accepted gate, fresh actual target scope, source/tool identity,
and post-execution native test tier/IDs/caches/output.

```sh
# Use only actual accepted static evidence from the identical run.
B2R_MULTIFILE_ACTUAL_GO="approved-native-$source_review_sha" \
python3 -B run_multifile_actual_r2.py native --root "$tool_root" --reader "$reader" \
  --original "$source_workspace" --prepared "$source_plan" \
  --source-proof "$source_review" --out "$fresh_run" \
  --static-gate "$actual_accepted_static_gate" \
  --static-gate-sha "$actual_accepted_static_sha"
```

Actual historical outcome: 2/2 uncached native Blood tests, both Pure,
each one actual case, no process or output. The static report verified
all 236 authored call assertions, 208 observed Eq trait-operation rows,
306 nested evidence rows and 10 structural graphs / 568 transfers.
Type-only dependencies retain exact source and prior Contract/header
receipts; no current-body proof fabricated. See actual-metrics.json for
actual digests and limitations. Rust execution/equality needs its
separate generated-prefix and dependency/runtime evidence.
