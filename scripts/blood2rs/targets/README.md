# Checked external targets

See [the pinned Switchblade acceptance checkpoint](SWITCHBLADE.md) for measured scope and the remaining app boundary.

`target.py` translates a selected, **single-package** slice without edits to
the upstream checkout or generated Rust. `--workspace-check` is a separate
original-workspace check, **not** an application translation.

## Reproduce

Use Python 3.11+, Git, the pinned [Blood](../../../conformance/upstream.toml)
source checkout and matching official distribution (the `blood` executable and
sibling `std-store`), Rust and a native C toolchain. Start with trusted
checkouts and executable inputs. `--verify` runs both sets of tests; offline
package resolution is not a sandbox for test code.

```sh
# From Heme's root, after checking out the revisions below:
#   anomalyco/blood       v0.0.28   c3b7430d145ebedb7248e0b92a86780d14c8c211
#   anomalyco/switchblade v0.1.25   2398cb866bc79787ecbebb255540b96c3591e1c4
BLOOD_SRC=/path/to/blood
SWITCHBLADE=/path/to/switchblade
BLOOD_BIN=/path/to/toolchain/blood
B2R=scripts/blood2rs
RUN=$(mktemp -d)
export B2R_JOBS=1 CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$RUN/cargo"

translate() {
  name=$1; dest=$2; shift 2
  python3 "$B2R/target.py" --source "$SWITCHBLADE" --blood "$BLOOD_SRC" \
    --compiler "$BLOOD_BIN" --target "$B2R/targets/switchblade-$name.json" \
    --out "$RUN/$dest" "$@"
}

translate matcher stage --stage-only
translate app inventory --workspace-inventory
translate app check --workspace-check

# With a trusted cache prepared by Blood's own pkg fetch, also require
# pkg fetch --offline AND pkg fetch --offline --frozen to match package.lock.
# translate app frozen --workspace-check --native-cache "$BLOOD_PKG_CACHE/native"

# Preload Cargo's registry and crate cache once if needed.
cargo fetch --locked
for tool in matcher color calc spring handoff render-plan; do
  translate "$tool" "$tool" --cache "$RUN/parser-cache" --verify || break
done
```

Use a fresh output directory outside all three repositories on every run.
The optional shared parser cache consists of **trusted local pickles**.
The generated crate depends on this checkout's `heme-rt` by path. Reuse
`CARGO_TARGET_DIR` for all slices to avoid compiling the runtime repeatedly.

## Translate an original declaration, file or package

This example uses the pinned checkout above. Set `SOURCE` to
another trusted Git checkout and change `package`, `namespace` and `roots`
in the JSON to try your own code. The revision must equal its Git HEAD.
The package is a subdirectory with a tracked `package.blood`. A file root is
relative to that directory, not the repository. No registration or generated
Rust edits are required for a supported target.

```sh
SOURCE="$SWITCHBLADE"
REV=$(git -C "$SOURCE" rev-parse HEAD)
cat >"$RUN/example.json" <<EOF
{"name":"example-slice","revision":"$REV","package":"libs/ui",
 "namespace":"ui.motion","roots":["spring.blood::finite_pose"]}
EOF
python3 "$B2R/target.py" --source "$SOURCE" --target "$RUN/example.json" \
  --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" --cache "$RUN/parser-cache" \
  --out "$RUN/example"
```

Inspect `$RUN/example/receipt.json` and `$RUN/example/crate/src/spring.rs`.
The check brings in `Pose` without listing it as a root. The example
**generates Rust, but does not compile it**. The generator can also warn
about std signatures that require compile-time expansion; this method uses
neither those derivers nor a host runtime.

Add `--stage-only` for Blood checks
without generation. To verify a trusted whole leaf package instead, try
`"package":"libs/ui_handoff","namespace":"ui_handoff","roots":["@package"]`
with `--verify` and a fresh `--out`; verification requires at least one test.
The example declaration alone has none. See below for unsupported boundaries.

## Recipe

The only configuration is a name for the generated crate, exact Git revision,
package directory, namespace and roots. A root is a package-relative
`.blood` file (kept byte-for-byte) or `path.blood::name` (one declaration).
Use `path.blood::package.subnamespace.Name` when a declaration belongs to
a subnamespace. An unqualified name selects only the configured namespace,
not an arbitrary leaf match. Two names for the same root are refused.

For a mixed test file, `"path.blood::test:exact original title"` selects
one named test declaration. Repeat it with different titles to select more.
Titles are exact, case-sensitive AST names; no regex, wildcard, line number,
or implicit capability exclusion. This requires a full strict parse, and
the receipt's `test_selection` records the file SHA and both selected and
unselected test names and byte ranges. This is a **slice**, not a full
file pass. An additional whole-file root still includes all its own tests.
Review any dependencies before enabling test execution; selecting a test
by name does not imply that it is pure.

Examples on the pinned Switchblade source:
- [datetime](switchblade-datetime.json): the original 36 datetime tests
  provide their own deterministic clock where needed.
- [convert](switchblade-convert.json): 21 unit, edge and expression tests,
  plus 31 of 32 cases from `convert_tests.blood`. The remaining case asks
  for `std.sys.Host` and the application test layer, so it is not selected.
  Test selection is positive and revision-pinned, not a change to that file.

Use `translate datetime date-stage --stage-only` and
`translate convert convert-stage --stage-only` to inspect the dependency
closure without executing tests. Use fresh destinations and `--verify`
to request the paired execution gate.

Use the sole root `"@package"` for a whole leaf library. This includes
all its Blood files (tests included) and its original `package.blood`.
The library must declare `caps: []`, match the namespace and contain no
nested packages, dependencies, FFI, entry point or platform settings.
See [matcher](switchblade-matcher.json), [pose](switchblade-pose.json) and
[handoff](switchblade-handoff.json).
The reader uses committed blobs and ignores working-tree changes.
Symlink inputs, ambiguous symbols and path traversal are refused.

1. Read the selected revision's Git blobs. Stage the roots in a fresh workspace
   with a synthetic package (no additional capabilities or host link options),
   or the original capability-free library manifest for an entire package.
2. For each unbound-name diagnostic from the real compiler, search the strict
   signature index for **one** matching declaration. A missing associated
   function can also produce a trait diagnostic. Only follow this when
   the checker names an in-package receiver type and method, the original
   strict AST has a matching dotted static call at that byte position and
   the candidate is a unique function. This is not trait inference.
   Keep its namespace,
   attributes and source bytes; mask other declarations with spaces while
   preserving line breaks and UTF-8 byte offsets. Repeat the offline check.
   Only a clean final check succeeds. Ambiguities, incomplete indexes, other
   unresolved diagnostics, no progress or the round limit stop translation.
3. For translation, add the matching Blood std sources and pass the resulting
   program to the ordinary generator, with strict source parsing and a
   separate parse cache for the external program. Reject output-path collisions, missing
   outputs, translation messages and omissions. No edits to generated modules,
   application-specific symbol lists, or text-fixup patches are applied.
4. With `--verify`, check the generated crate (including test targets), execute
   Blood tests in a separate native workspace and run the Rust library tests.
   Match each parsed test's source path and qualified name to a completed
   native test (all cases, no cached verdicts) and the corresponding Rust
   test's module and function name. Require matching totals, no skipped,
   omitted, ignored, failed or refused tests and no duplicate test names.
   This checks which tests ran, not semantic equivalence of the programs.
  `--verify --release` checks both Blood and Rust in release mode and
  insists on the corresponding native report. The default is dev. A
  release pass does not erase a dev failure.

The optional `--verify-budgets` mode additionally refuses unsupported
original allocation-budget contracts and requires an exact source-bound,
test-only heap allocation guard for each supported function. It currently
supports only a single `@budget(max_heap_allocs: N)` with a compiler-style
unsigned decimal u64 literal. It uses the existing Heme test Counting
allocator and leaves the compiled production code uninstrumented. The
separate allocation-budgets.json receipt records original declaration
identity and generated guards; it does not count how many functions were
actually called. Ordinary legacy generation and the ordinary functional
test gate are unchanged. The original compiler's runtime budgets,
max_steps, max_buffer_copies, unsupported/nested budget attributes, and
other resource effects are not inferred.

### Compiler facts and native emitter

Provide the actual reader binary and patch from the
[schema-2 compiler reader](../experimental/compiler-facts/schema-v2.md) or
its [verified v2.1 revision](../experimental/compiler-facts/schema-v2.1.md)
(`compiler-v2.1.patch`, recommended here; not the earlier hbench-specific patch):

```sh
translate segment native --export-only --exporter "$READER" --adapter-patch "$PATCH"
translate matcher typed --exporter "$READER" --adapter-patch "$PATCH" --verify
# Re-run the selection and check, not the exporter. Reuse this same
# segment's semantic data with the Python emitter:
translate segment reused --exporter "$READER" --adapter-patch "$PATCH" \
  --reuse-export "$RUN/native"
# Independently compare reported definition anchors with original
# compiler Surface declaration ranges. Synthetic anchors remain labeled.
python3 scripts/blood2rs/audit_export.py "$RUN/native/native" > declaration-audit.json
```

`--export-only` skips Python code generation, **not** selection or checking.
It writes the reader's original syntax and semantic reports, source paths and
SHA-256s to `native/<source>/{syntax,facts}.json` and `native/manifest.json`.
The manifest uses absolute paths; regenerate it if the directory moves.
The patch is optional for export-only if not reusing the result. Reuse
requires a trusted previous export and matching compiler, reader, patch,
specification, workspace and both raw reports for every selected file.
Checksums protect against accidental staleness, not a forged export. The Python path instead writes
validated, provenance-enriched sidecars under `facts/`. Both modes reject
stale source bytes, changed workspaces and out-of-range definition anchors.
`dependencies.json` records direct compiler observations by caller, target
and provenance. Missing locations stay null, not guessed from names.
A compiler-reported definition anchor is not the caller's expression span.
Generated implementations may inherit a parent's start offset and a
synthetic length. Anchors are observations, not source slicing boundaries:
only strict parser declaration spans select source.

### Complete native Blood-to-Rust workflow

The following performs the same Spring source selection through the
actual Blood-native translator. Build the two compiler readers and the
native emitter against the pinned versions; all these directories must
be fresh and outside the original checkouts.

```sh
F="$B2R/experimental/compiler-facts"
PATCH="$(realpath "$F/compiler-v2.3-value.patch")"
SYNTAX_BASE="$(realpath "$F/compiler-v2.1.patch")"
"$F/build-reader-v2.sh" "$BLOOD_SRC" "$RUN/reader-v23" "$PATCH"
READER="$RUN/reader-v23/blood-facts-v2"
"$B2R/native/compiler/build_syntax_reader_from_combined.sh" \
  "$BLOOD_BIN" "$BLOOD_SRC" "$SYNTAX_BASE" "$RUN/syntax-reader"
NATIVE="$RUN/blood2rs-native"
(cd "$B2R/native"; "$BLOOD_BIN" check --offline; \
  "$BLOOD_BIN" build --offline --dev -o "$NATIVE")

translate spring spring-export --export-only --batch-reader \
  --exporter "$READER" --adapter-patch "$PATCH"
B2R_FACTS_STRICT=1 translate spring spring-python \
  --exporter "$READER" --adapter-patch "$PATCH" \
  --reuse-export "$RUN/spring-export" --cache "$RUN/parser-cache" \
  --canonical-bindings --verify-budgets --verify

python3 "$B2R/target_native.py" --export-run "$RUN/spring-export" \
  --compiler "$BLOOD_BIN" --native-emitter "$NATIVE" \
  --syntax-reader "$RUN/syntax-reader/blood-syntax" \
  --out "$RUN/spring-native" --verify
```

The current semantic batch reader uses the verified v2.3 ValueBody full
patch. It preserves v2.2 output in the verified existing Spring scope and
adds actual checked Access details for the previously missing Matcher body.
The private runtime query database layout differs; use fresh batch output.
The independent
syntax entry uses the v2.1 full patch plus the explicit test and allocation
budget projection overlays; do not pass the v2.2 or v2.3 patch to its fixed-source
recipe. The independent compiler parser exports original ordinary test items as
well as non-test Surface expressions. The native wrapper verifies the
raw export, reprojects **only syntax**, invokes the Blood-native audit
and Rust emitter, supplies an ordinary Cargo manifest for the explicit
reviewed runtime crates, checks Rust, and optionally executes both
original Blood and unedited generated Rust tests. Every source allocation
budget must have a real compiler-projected argument and the reviewed
test-only Rust guard. The verification requires exact original guard IDs
and completed tests, not a guessed limit from a source annotation or
per-function call coverage. Older syntax-only reports without links refuse.
Exact checked test names and source bytes must match each Cargo harness result. Runtime,
workspace, reader and generated module digests are recorded and checked
again. Python is still used for staging and orchestration, not generating
Rust in this path. It does not launch Switchblade or platform hosts.

A detached trusted reader bundle may also be imported instead of
running the reader during export:

```sh
translate spring spring-export-import --export-only \
  --exporter "$READER" --adapter-patch "$PATCH" \
  --import-checked /path/to/verified-reader-reports
```

This requires a portable reports.json from the **same actual** compiled
reader and patch, exact staged workspace digest, and raw report digests.
The source is checked afresh. The receipt explicitly records
`export_origin: verified-imported-reports`; no reader invocation is
claimed. A different reader build/platform requires a fresh export.
The native wrapper then accepts this normal, verified export-only
receipt as above. Never import arbitrary third-party evidence.

With the verified [v2.2 batch reader](../experimental/compiler-facts/schema-v2.2-batch.md)
and its exact full patch, use the ordinary checked export entry:

```sh
BATCH_PATCH="$(realpath "$F/compiler-v2.2-batch.patch")"
"$F/build-reader-v2.sh" "$BLOOD_SRC" "$RUN/batch-build" "$BATCH_PATCH"
BATCH_READER="$RUN/batch-build/blood-facts-v2"
translate spring spring-batch --export-only --batch-reader \
  --exporter "$BATCH_READER" --adapter-patch "$BATCH_PATCH"
```

The wrapper invokes the actual checked compiler reader once for all
selected source files, validates every JSONL envelope and all workspace
and producer digests, and preserves its original wire/stderr under
batch-reader/. It then writes the ordinary native manifest for reuse.
No partial batch is treated as a successful export. Use suitable
bounded batches for large packages; we measured the five-file scope,
not the entire app.

For strict Python generation, `--canonical-bindings` additionally checks
the exact original compiler definition anchor for each reviewed
user direct-call or trait-emission route. This is not a general
namespace rewrite or proof of arbitrary dynamic dispatch. The separate
canonical-bindings.json ledger differentiates available proofs from
consumed reviewed routes. Unsupported or unproven targets do not acquire
a name, type or ownership fact by spelling alone.


## Reading the result

`receipt.json` has distinct statuses: `inventory`, `workspace-checked`,
`checked`, `exported`, `translated`, `tested`, `interrupted` or `incomplete`.
Read the last successful phase and command logs rather than counting an
output directory as a success. `input_files` is the candidate pool, **not**
the number translated. `root_files`, `selected_files`, `added_declarations`
and `translated_files` measure different stages. `files` gives original
and staged digests. `std_paths` distinguishes calls from function values
syntactically; `runtime_uses` is the generator's demand, not a guarantee
that the runtime provides every item.

The closure is checker-driven, not a whole-program reachability proof.
It cannot infer all implicit trait implementations, derive expansions or
platform-specific choices. The pinned presets are regression inputs, not
an assertion that every scope translates. The pose and segment examples
select declarations for native generation, not test suites. Matcher,
color, calc and spring select whole source and test files. Calc and color
share the input-text suite; do not double-count it.

`handoff`, `render-plan`, `doc`, `authority`, `plugin`, and `bwasm` are
whole-package targets. Use `--stage-only` to separate a source check from
translation of a new target, then `--verify` in a fresh directory. These
recipes include every declaration and test in the original leaf package;
no per-target Rust edits or host libraries are supplied.

The app recipe is for `--workspace-inventory` / `--workspace-check`.
These copy all tracked file bytes, preserve manifests and lock, and report
the declared package order, external dependencies, native sources and
FFI boundaries. The offline resolver only seeds the pinned Blood checkout;
the optional native cache must come from a trusted installation, not an
arbitrary unpacked directory. No shell, GUI or platform library is built or
started by these modes. No Rust application is produced. Package-aware
linking, platform adapters and full application behavior remain separate
work even after a clean Blood check.

## Entry-owned package graph

Inventory the exact regular entry and declared host/ABI boundaries using
source ASTs (this does not run the program):

    python3 scripts/blood2rs/host_inventory.py --source "$SWITCHBLADE" --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 --entry-package switchblade --out "$RUN/host-boundaries.json"

For the pure plugin.host package, the new package graph driver stages its
actual declared dependencies bwasm and plugin before generation:

    python3 scripts/blood2rs/package_graph.py --source "$SWITCHBLADE" --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" --root-package plugin.host --out "$RUN/plugin-graph" --stage-only

Omit `--stage-only` to generate and Cargo-check Rust crates in dependency
order. A failed dependency blocks its consumers. The graph must be free of
entries, FFI, capabilities, native files and locked external packages.
All package manifests and tracked sources are preserved.

For trusted tests only, replace `--stage-only` with `--verify --release`
and use a fresh output path. This runs **native code** and is not a sandbox.
Neither the application nor its platform hosts are exercised. Release mode
is explicit; omit `--release` for a separate dev run. Reuse local caches via
`--cache "$RUN/parser-cache" --cargo-target-dir "$RUN/cargo-target"`.

- All crates must pass offline `cargo check --all-targets` before any tests.
  Each package must have an unambiguous, nonempty test set.
- One independent Blood workspace runs all graph tests without cached
  verdicts. Per-crate `cargo test --lib --locked --offline` runs in the
  same profile. Match each original (source path, qualified test name)
  with each generated (crate, module, function); reject skips, partial
  results, shared-name collisions within a crate and changed staged files.
- `receipt.json` distinguishes `checked`, `checked-rust-graph` and
  `tested-rust-graph`. A compile pass does not imply a test pass.
  Only the last status records the complete paired result. Tests passing
  on both sides are not an equivalence proof or a whole-application port.

To run the original whole leaf-package tests without manually selecting
declarations, use the preset root @package; for example
switchblade-render-plan.json and switchblade-handoff.json. That mode
requires an explicitly capability-free, dependency-free, FFI-free
package and uses its original package.blood file.

## Count verified scopes

Use fresh output directories from the current `target.py --verify` or
`package_graph.py --verify` entry points (keep each complete run and
its logs). For example, after running the two slices and the graph:

```sh
python3 "$B2R/scope_report.py" "$RUN/date-run" "$RUN/convert-run" "$RUN/plugin-graph"
```

This is a report over trusted local results, not a substitute for a rerun.
It rechecks named Blood and Rust logs, execution counts and Cargo/native
profiles. It rejects missing or partial receipts, duplicate receipts,
mixed revisions/compilers, moved tests and mismatched inputs. Older runs
without explicit profile and per-test evidence must be rerun.

One paired execution means one original test run on both sides. A case
repeated by a graph and a slice, or by two profiles, counts once in the
distinct total, by pinned path, original blob digest, byte range and Blood
test name. Per-profile totals can overlap. Files only ever translated as
declaration slices are counted separately. Explicitly unselected tests
are not passes; tests never selected by any recipe are not inventoried.
There is intentionally no application-wide compatibility percentage.

## Combine slices into one crate

To test interactions between several slices, repeat `--target` on
`target_combine.py` instead of running them separately. For example:

```sh
python3 "$B2R/target_combine.py" \
  --source "$SWITCHBLADE" --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
  --target "$B2R/targets/switchblade-matcher.json" \
  --target "$B2R/targets/switchblade-calc.json" \
  --target "$B2R/targets/switchblade-color.json" \
  --target "$B2R/targets/switchblade-datetime.json" \
  --target "$B2R/targets/switchblade-convert.json" \
  --out "$RUN/combined" --verify
```

The wrapper accepts trusted slices of one revision, package and namespace.
It deduplicates identical roots and discovers test identities from the pinned
sources **before** invoking `target.py`. It refuses `@package`, whole-file
versus partial overlaps, and conflicting named test sets for a shared file.
A named slice must never expand to host-dependent tests via another member.
It does not inspect host effects: review selected tests before using
`--verify`. There is no assumption that an omitted test is unsafe or failing.

`combined-target.json` is a reusable ordinary spec. `combination.json` records
the contributing specs, test names, original byte spans, source digests and
the checked union. `run/` is a fresh `target.py` output directory. A test
present in multiple members must run only once per language. This checks
one larger program; running it does not increase the count of distinct tests
already verified in individual slices. `--stage-only` stops at Blood checks;
otherwise generation is the default and `--verify [--release]` opts in to
running both languages. `--cache` has the same trust requirements as above.

## Run the nonoverlapping acceptance set

```sh
# Without --verify, prints the plan and runs no compiler, generated code or tests.
python3 "$B2R/tested_scopes.py" --source "$SWITCHBLADE" --blood "$BLOOD_SRC" \
  --compiler "$BLOOD_BIN" --out "$RUN/scopes" --verify
```

Use only on trusted sources. This runs the existing drivers serially in fresh
directories under one output root. It checks Spring, handoff, render-plan,
document and authority in dev mode, the five merged source slices in one
dev crate, then the pure `plugin.host` dependency graph in release mode.
The latter also tests `bwasm` and `plugin`, so they are not tested separately.
It does not launch the Switchblade app. The `acceptance.py` step includes
workspace inventory, not a full workspace Rust build. See
`summary.json` for the receipt-backed test totals by profile. A failed
step or overlapping test identities prevent a successful final summary.

### Reproduce the seven checked scopes separately

The seven original checks were measured in separate runs, not by one fresh
invocation of the wrapper above. Use the variables and `translate` function
from **Reproduce**, an already populated Cargo cache and fresh output paths:

```sh
(
  set -e
  translate spring      seven/spring      --cache "$RUN/parser-cache" --verify
  translate handoff     seven/handoff     --cache "$RUN/parser-cache" --verify
  translate render-plan seven/render-plan --cache "$RUN/parser-cache" --verify
  translate doc         seven/doc         --cache "$RUN/parser-cache" --verify
  translate authority   seven/authority   --cache "$RUN/parser-cache" --verify
  python3 "$B2R/target_combine.py" \
    --source "$SWITCHBLADE" --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
    --target "$B2R/targets/switchblade-matcher.json" \
    --target "$B2R/targets/switchblade-calc.json" \
    --target "$B2R/targets/switchblade-color.json" \
    --target "$B2R/targets/switchblade-datetime.json" \
    --target "$B2R/targets/switchblade-convert.json" \
    --cache "$RUN/parser-cache" --out "$RUN/seven/combined" --verify
  python3 "$B2R/package_graph.py" \
    --source "$SWITCHBLADE" --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
    --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 --root-package plugin.host \
    --cache "$RUN/parser-cache" --cargo-target-dir "$CARGO_TARGET_DIR" \
    --out "$RUN/seven/graph" --verify --release
  python3 "$B2R/scope_report.py" \
    "$RUN/seven/spring" "$RUN/seven/handoff" "$RUN/seven/render-plan" \
    "$RUN/seven/doc" "$RUN/seven/authority" "$RUN/seven/combined/run" \
    "$RUN/seven/graph" >"$RUN/seven/report.json"
)
```

At the pinned revision the reference counts were 16, 15, 15, 18, 21
and 138 in dev, plus 54 in release: 277 distinct original tests. The
historical `bwasm` dev run did not pass; release is a different profile.
Review actual counts in `report.json`, not this baseline, after any change.

## Verified complete whole-Matcher source selection

With the new v2.3 reader patch, use the same public checked export and
native target entry for the original `switchblade-matcher.json` recipe.
It preserves both complete root files and the automatic coordinate-preserving
dependency slice of search.blood. Actual 33/33 selected declarations emit
unchanged Rust, Cargo check and all seven named original tests pass in both
languages; all 21 original budget guards match exact compiler-projected
arguments. The prior v2.2 whole-scope refusal remains correct for those
older reports; do not manufacture checked body facts or silently omit a
source declaration. v2.3 also passed the independent unchanged Spring
81-declaration, 16-test, 16-guard regression. See the actual
`experimental/compiler-facts/reader-results-v2.3.json` and the native README.

## Observe the original manifest entry against its complete workspace

This is an entry-reference workflow, not yet a Rust desktop application
conversion. First perform a complete pinned original-workspace check of all
local and locked packages. For a workspace with locked native archives, use a
trusted cache prepared by the official Blood package installer and require
the offline frozen check shown above.

```sh
translate app original-check --workspace-check --native-cache "$BLOOD_PKG_CACHE/native"
python3 "$B2R/workspace_entry_facts.py" --source "$SWITCHBLADE" \
  --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 \
  --entry-package switchblade --blood "$BLOOD_SRC" --compiler "$BLOOD_BIN" \
  --reader "$FACTS_V23" \
  --patch "$B2R/experimental/compiler-facts/compiler-v2.3-value.patch" \
  --workspace-check-run "$RUN/original-check" --out "$RUN/entry-observation" \
  --follow-rounds 1 --max-observed-files 8
```

The separate projection retains the entire original source and package lock.
Its only workspace-manifest change adds the exact pinned local `std` source
member needed by the experimental reader. Locked package cache directories
remain outside the checkout as required by Blood. Every locked Blood source
used as a compiler item-anchor location is checked against the exact upstream
Git blob. Each batch retains completely raw JSONL and separately validated
entry-only reports; these are **not** ordinary slice import manifests.
The exact source entry comes from its package manifest and checked compiler
declaration/body, never a guessed `main` or a textual call search.
`entry-cone.json` lists observed application definitions and distinct pending
source files, unresolved identities, standard/runtime and locked boundaries,
and checked calls without a definition reference. Follow rounds are explicitly
bounded and stop without declaring successful Rust translation. No actual host
program, callback, GUI, or host library is linked or executed.

The initial one-type compiler-derived ABI gate supports the actual
`ui.Capabilities` storage declaration even when no committed C header asserts
that layout. It uses the pinned official compiler's `show --expanded` in an
explicit offline environment (0.0.28's `show` verb has no `--offline` flag),
then C and Rust metadata-only compile assertions. It is not a substitute for
the separate tracked-header or callable FFI ABI gates.
