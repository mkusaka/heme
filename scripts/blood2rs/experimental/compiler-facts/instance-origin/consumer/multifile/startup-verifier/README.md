# Original startup hotkey comparison (development verification)

This optional verifier covers exactly the pinned original startup hotkey root,
its original helper and nominal enum. No app launch, OS hotkey registration,
or whole-application equivalence is claimed. The original source declarations
are reconstructed without changes from the pinned v0.1.25 Git tree; only
unselected bytes are replaced with spaces while preserving source coordinates.
The new authored tests use nine explicit variant cases and two Spotlight
states: 18 helper assertions and 162 root assertions. Both original static
`@budget(max_heap_allocs: 0)` declarations were independently checked against
actual compiler Contracts. That is not a dynamic allocator measurement.

The historical comparison used the exact original source fixture, explicit
Blood std source and stock native test runner. The actual test was Pure,
one uncached completed case, no process or output. The separately generated
Rust counterpart is outside this verifier's scope. See `actual-metrics.json`
for exact revision, source/case, reader and historical actual receipt hashes.

## Reconstruct source only

Use canonical absolute paths, trusted locally installed tools, and existing
pinned repositories. The parent directory's public recipe and shared cases
are independently pinned. This command writes a fresh isolated source
workspace; it invokes neither the compiler nor tests.

```sh
python3 -B ../prepare_startup_blood_source.py \
  --switchblade "$switchblade_source" --blood "$blood_source" \
  --git "$git_binary" --git-sha256 "$git_sha" \
  --cases "$startup_cases" --out "$fresh_source_workspace" > "$fresh_source_plan"
cmp "$fresh_source_plan" source-prepared.json
```

The historical source review can be independently replayed with the original
actual V26 parser-only output directory, the exact reader and source
workspace at the paths recorded in those original command receipts. These
raw reports are not included here.

```sh
PYTHONPATH=. python3 -B verify_startup_source.py \
  --prepared "$source_plan" --root "$historical_source_workspace" \
  --switchblade "$switchblade_source" --blood "$blood_source" \
  --git "$git_binary" --git-sha "$git_sha" \
  --syntax "$historical_parser_receipts" --syntax-reader "$syntax_reader" \
  --cases "$startup_cases" --out "$fresh_source_review"
cmp "$fresh_source_review" source-only-startup-independent.json
```

The exact pinned public preparation recipe was rerun and reproduced the
historical 686-file source plan byte-for-byte. The portable source review,
static graph receipt and native result receipt were also replayed
byte-for-byte from the unchanged historical actual data (no new compiler
or test run during these replays). These are separate facts; rebuilding
the source does not imply path-dependent compiler receipts or timing hashes
can be recreated on another machine.

## Optional isolated original-test execution

Only run with authorized exact pure fixture development scope and reviewed
toolchain. The guarded runner requires an explicit absolute tool root,
an explicit absolute `--reader` and exact source plan/review/hash identities.
The toolchain layout and file SHA-256 pins are in the runner's `PINS`;
the tools are never downloaded or substituted. Every selected invocation
uses isolated private HOME/cache/DB and offline configuration. The scope
marker is a runner preflight, not an authorization mechanism.

```sh
export PYTHONPATH=.
B2R_STARTUP_ACTUAL_GO="approved-facts-$source_review_sha" \
python3 -B run_startup_actual.py facts --root "$tool_root" \
  --reader "$semantic_reader" --original "$fresh_source_workspace" \
  --prepared "$source_plan" --source-proof "$source_review" \
  --out "$fresh_run"
```

The facts phase performs selection-only listing and the normal three-file
static compiler extraction; it does not execute selected code. Pass the
actual command and receipt hashes, actual exact source/test Surface and
runner path to `verify_startup_actual.py --help`'s explicit arguments. That
read-only verifier checks all three original declarations, both compiler
budget Contracts, 180 actual source-aligned argument/checked assertion
bindings, actual Access/ownership and scoped effects. It will reject unknown
types or calls, missing/extra source observations and incompatible receipts.
Historical replay accepts only the exact historical runner SHA or the
same current runner module. The raw receipts are not rewritten.

Only an accepted same-input independent static gate may be used for the
runtime fixture comparison.

```sh
B2R_STARTUP_ACTUAL_GO="approved-native-$source_review_sha" \
python3 -B run_startup_actual.py native --root "$tool_root" \
  --reader "$semantic_reader" --original "$fresh_source_workspace" \
  --prepared "$source_plan" --source-proof "$source_review" \
  --out "$fresh_run" --static-gate "$accepted_static_gate" \
  --static-gate-sha "$accepted_static_gate_sha"
```

For read-only native-result verification, `verify_startup_native_receipt.py
--help` identifies explicit inputs for the previous list, normal and
native actual command/receipt hashes, accepted static gate and result
pins. It checks the selected file/DefId, Pure/TargetPure observed native
tier, one completed uncached case, no process/output, exact pre/post
source/tool receipts and reconstructs the native result bytes. It never
launches compiler/tests. If actual inputs cannot be recovered, preserve
that limitation instead of treating the source-only planning data as
runtime evidence.

No binary, private workspace path, raw report, original application source,
credential, external host invocation or cache is included in this package.
