# Original CLI onboarding same-input comparison

An optional development verification slice for Switchblade v0.1.25
(`2398cb866bc79787ecbebb255540b96c3591e1c4`) with pinned Blood v0.0.28
(`c3b7430d145ebedb7248e0b92a86780d14c8c211`).

This covers exactly ten original declarations, including the 53-field
`CliOptions`, its checked default DAG, and the four-field mutation
`cli_open_onboarding`. It includes the original enums and exact constant
referenced by that closure. Five new authored Blood tests check the source
constructor and pages 0, 1, 2, and u64::MAX, **all 53 fields in each case**.
The 265 assertions are not independent manually implemented Rust tests: the
actual Rust emitter translated these exact authored Blood tests, alongside
the ten original declarations. The resulting Rust was compiled and executed
unchanged. This is finite same-input comparison, not an all-input theorem or
proof of the original CLI/app, OS interactions, or dependency closure.

## Source preparation and distinct fallback

The original eight files are reconstructed from immutable Git blobs. Only
unselected bytes are replaced with spaces, preserving source coordinates,
original namespace, item attributes/docs, visibility, and exact source
ranges. In both workspaces the complete explicit standard-library source
set is 681 files, and there are 692 total source files. The included
`base-source-plan.json`, `anchored-source-plan.json`, and
`onboarding-cases.json` are reviewed source metadata/case inputs, not
compiler raw reports or new semantic proof claims.

The original first exact nine-file semantic extraction failed with
`app/app_types.blood: no semantic facts ... 0 bodies`, while the separate
three function-bearing files were actually observed. That earlier failure
did not prove unsupported programs convertible. For the second attempt,
six **unused private scalar receipt-anchor functions** were appended after
the end of six type-only files. Every earlier original declaration and mask
byte, every original dependency, and every authored test/input byte remains
exactly identical. Only the new workspace's actual nine-file compiler raw
reports and separately independently accepted static gate were used for
emission. No receipt-anchor or generated derive stub was selected or emitted.
The two plans and the earlier refusal remain distinct.

The source-only recipe reconstructs the exact test bytes, both original
masks, all 681 std blobs, and the optional six append-only receipt anchors.
It has no compiler or test command. Use canonical absolute paths and
the exact known source Git executable, with its expected SHA. For the
historical anchored reconstruction, the pinned actual first refusal receipt
is an explicit prerequisite. Do not invent it or substitute unsupported
nominal proof. The receipt's SHA is in the anchored plan.

```sh
# Source-only, no compiler or test execution.
# Each output path must be fresh, outside existing inputs.
python3 -B prepare_onboarding_fixture.py base \
  --switchblade "$switchblade_source" --blood "$blood_source" \
  --git "$git_binary" --git-sha "$git_sha" \
  --workspace-out "$fresh_base_source" --out "$base_reconstruction_receipt"

python3 -B prepare_onboarding_fixture.py anchored \
  --switchblade "$switchblade_source" --blood "$blood_source" \
  --git "$git_binary" --git-sha "$git_sha" \
  --base-refusal "$actual_independent_first_refusal" \
  --workspace-out "$fresh_anchored_source" --out "$anchored_reconstruction_receipt"
```

Alternatively pass `--verify-existing` instead of `--workspace-out` to
reconstruct in memory and compare every actual historical fixture source
byte without creating another workspace. The two historical source replays
were actually performed in this verification milestone.

## Read-only paired proof replay

`verify_onboarding_pair.py --help` identifies the explicit immutable input
paths, actual independent static gate, actual original native and generated
Rust phase command/result hashes, exact consumer build and controls, and the
separate CI observation receipt. The raw actual files and binaries are not
included in this source package. The accepted independent semantic/static
receipt is a prerequisite, not synthesized by this verifier. The actual
historical phase receipts are path-bound; do not edit them to reproduce a
historical hash at a different workspace.

The pair verifier:

* Reconstructs and rechecks both complete source maps from exact original
  Git blobs, source plans, first refusal, and exact authored case bytes.
* Requires actual independent checked Contract/Access/source evidence
  for all ten original declarations, exact 53 defaults and four mutating
  fields, and all five authored tests. The first static refusal was kept
  and narrow actual source-backed generated-metadata and terminal-owning-
  field take projection were separately revalidated before actual tests.
* Rechecks the original selection-only list and **uncached** native results
  for exactly five canonical DefIds, each observed Pure, one completed case
  and no test process/output. Reconstructs the complete actual native
  result receipt byte-for-data. The actual runner used private offline
  cache/DB and explicit source and tool pins.
* Checks that the emitter's fresh normal-nine-file facts differ only by
  the added provenance fields and match nine actual V26 source-checked
  syntax files; audit selects/emits exactly 15 declarations. The exact
  accepted checked native emitter build and all 16 corrected scalar
  Constant negative controls are pinned.
* Checks the unmodified generated source against the independently
  checked case table: exact 53-field constructor defaults in **each**
  test, original 53 nominal field types, field-by-field expected
  assertions, constant identity/value, and original exact four-field
  Rust mutation shape. Only the known emitted shape is accepted. This
  is a narrow generated-source check, not a general Rust AST proof.
* Rechecks actual generated Rust compile/list/test phase command/result
  digests and exact five successful authored test names. Six altered
  generated-source controls (assertion, constructor, call, const, root
  mutation, extra test) were refused without executing altered code.
* Checks the separate curated actual CI observation from
  [run 53129899073, runtime job 164523806652](https://github.com/mkusaka/heme/actions/runs/53129899073/job/164523806652):
  the same unchanged generated test crate bytes, real locked runtime
  and five successful authored tests. This verifier verifies that
  recorded observation; it did not independently download the CI log.
  The original Blood native 5/5 was executed in the isolated local
  verification, **not** in the recorded CI job.

See `actual-metrics.json` for path-neutral exact receipt/hash identities
and observations. A new compiler/test invocation, whole-application
conversion, all-input proof, or host execution is not performed by these
read-only source/receipt tools. When required original actual artifacts are
not available, preserve that limitation rather than claiming test completion.
