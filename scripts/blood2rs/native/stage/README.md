# Blood-native staging and scoped verification (experimental)

Separate Blood package from the native Rust emitter. For the four pinned
external source scopes the [normal native workflow](DIRECT_CONVERSION.md)
converts and verifies without Python in the execution path. The existing
Python `target.py` and its checked dependency closure remain available for
other experimental routes and comparison. No original upstream sources
are changed.

## Phase 1: replay a recorded check closure

The Blood core consumes a source-index catalog (committed blob text,
SHA-256, strict original declaration and namespace spans, AST-indexed
direct calls, parse refusals). It independently implements positive root
and test selection, canonical namespace matching, coordinate-preserving
byte masks, exact diagnostic-derived candidates, ambiguity and parse
failure refusals, deterministic monotone closure and final status checks.
It does not execute a child process. Python's temporary compatibility
producer only indexes source; for differential tests it separately
reconstructs old stages from archived check records and verifies their
final manifest/decisions before comparing every round's staged hash to
the Blood implementation.

Build a separate isolated copy of this package with pinned official Blood
v0.0.28, using the explicit source/cache/DB/output recipe in
[the direct workflow](DIRECT_CONVERSION.md). The historical replay and the
combined live routes share the same package.

From anywhere (replace absolute paths with your own verified pinned
checkout and a preserved, complete target.py stage-only or export-only
receipt directory, including all check-N.json records):

```sh
python3 scripts/blood2rs/native/stage/catalog.py \
  --repo /abs/switchblade --spec scripts/blood2rs/targets/switchblade-matcher.json \
  --evidence /abs/recorded-target-stage --out /abs/new-replay \
  --stage-exe /tmp/blood2rs-stage
```

The recorded transcript includes the exact raw compiler JSON and its
SHA, plus legacy staged path/hash for each iteration. The Blood
executable consumes the catalog and transcript at explicit byte
digests; output records `checked_live:false`, so replay is **not**
a fresh check. The driver verifies every final source byte, selected
declaration, unselected test, round decision and path/hash against the
old checked stage. For direct usage:

```sh
/tmp/blood2rs-stage --replay /abs/catalog.json <sha256> \
  /abs/transcript.json <sha256> /abs/new-report.json
```

Strict schema, path/symlink and UTF-8/range checks are fail-closed. The
catalog's declaration/call index is a trusted input producer in Phase 1;
byte/hash verification is not an independent parser proof. This historical replay route does
not replace Git snapshot or syntax indexing; the live route below does. Host/FFI, general
multi-package resolution, arbitrary traits and derivers are not implied
by a successful slice. Use a new output path in a caller-owned local
directory without concurrent writers.


## Phase 2: native Git, compiler checks and syntax indexing

Experimental live route. It invokes only explicitly hash-pinned local Git,
official Blood and syntax-only reader binaries, with fixed argv, allowlisted
environment, disabled Git lazy fetch/transports, offline check, and a
fresh private stage. Git snapshot uses HEAD + ls-tree + cat-file (regular
committed blobs), not worktree overlays or filters. An imported trusted
catalog is rechecked against all committed bytes before compiling the
selected package. `@package` live staging only allows the restricted
literal dependency/capability-free package manifest (including literal
batch fields); explicit sub-slices have a synthetic no-capabilities
manifest. There is no app build or test runtime. Compile-time Blood checking
still requires an authorized, trusted source repository.

```sh
blood2rs-stage --stage /abs/catalog.json <catalog-sha256> \
  /abs/pinned-repo /abs/git <git-sha256> /abs/blood <blood-sha256> /abs/new-stage
```

A complete live stage writes `receipt.json` only after a successful exact
package check and post-check staged-workspace digest verification, plus
`pinned/`, every raw `check-N.json`/stderr and per-round identity receipt.
A failed check leaves `start.json` with checked_live=false and raw evidence,
not a success receipt. The pure replay report format is intentionally not
accepted as a live receipt.

The stage-enabled compiler syntax-only reader (additive
`namespace_spans`, `stage_declarations`, `stage_calls`) provides an
alternative to Python's temporary catalog producer:

```sh
blood2rs-stage --index /abs/spec.json <spec-sha256> \
  /abs/pinned-repo /abs/git <git-sha256> /abs/stage-syntax-reader <reader-sha256> /abs/new-index
blood2rs-stage --stage /abs/new-index/catalog.json <catalog-sha256> \
  /abs/pinned-repo /abs/git <git-sha256> /abs/blood <blood-sha256> /abs/new-stage
```

The index command writes exact committed UTF-8 Blood blobs to fresh private
inputs, invokes only the syntax parser (no workspace analysis or application
execution), validates original source hash/path and AST IDs/ranges, records
per-file parser stdout hash, and reports parse refusals rather than guessing.
It never selects dependency declarations. Use the exact stage-enabled reader,
not an older emitter-only syntax exporter. Raw syntax reports need not all
be retained: their digests, source bytes and pinned producer identify them
for repeat extraction. A compiler parse catalog is syntax evidence, not
semantic binding evidence; only the fresh checker supplies that gate.

Synthetic actual-executable tests, including negative cases and small
official checks (no app runtime):

```sh
python3 scripts/blood2rs/native/stage/test_replay.py --exe /abs/blood2rs-stage \
   --git /abs/git --blood /abs/blood --work /abs/new-test-artifacts
```

For one native preparation command with no intermediate catalog handoff:

```sh
blood2rs-stage --prepare /abs/spec.json <spec-sha256> \
  /abs/pinned-repo /abs/git <git-sha256> /abs/stage-syntax-reader <reader-sha256> \
  /abs/blood <blood-sha256> /abs/new-preparation
```

This creates `new-preparation/index/catalog.json` and, only after the
independent committed-blob verification and actual successful offline type
check, `new-preparation/stage/{receipt.json,pinned/}`. Compiler-generated
synthetic zero-width call heads are counted as unpositioned observations,
never promoted to written direct call sites.

For another target over exactly the same committed package and positive
test-index scope, `--retarget <catalog.json> <sha> <new-spec.json> <sha>
<new-catalog.json>` updates the target spec while retaining the immutable
syntax index. Actual staging still independently reads and verifies Git
blobs and executes all checker rounds. A changed package, revision or
test-index scope requires a fresh syntax index.

## Actual original-source gates for this implementation

Pinned Switchblade v0.1.25, commit
`2398cb866bc79787ecbebb255540b96c3591e1c4`. Native original syntax index:
729 src files and 114 libs/ui files, zero parse/call-index errors. The
src catalog's 11,964 declaration identities and ranges are identical to
the prior strict signature index. The native parser preserves namespace
directives even in test-only signature-omitted files; two synthetic
zero-width callee observations are excluded from source-call eligibility.

| Original slice | Final staged files | Additional declarations | Fresh official checks |
| --- | ---: | ---: | ---: |
| Matcher | 3 | 3 | 2 |
| Spring | 5 | 0 | 1 |
| Color | 5 | 0 | 1 |
| Calc | 9 | 133 | 27 |

All final staged source bytes, selected spans and complete dependency-round
decisions match the prior Python checked staging. Each live workspace digest
was independently recomputed using the existing Python digest algorithm. These are
**source staging/typecheck** results, not claims of whole-app conversion
or additional Rust execution. The Spring single `--prepare` route was
also consumed by the validation-only Python `native_stage_import.py`
adapter, copying the exact checked stage for the existing semantic-export
workflow without invoking Python dependency selection.

The synthetic CLI tests may optionally receive `--reader /abs/stage-syntax-reader`
to exercise native prepare/mixed-test selection, catalog retarget refusal,
and capability-free full-package staging using the actual local compiler.

## Experimental pure multi-package graph stage

The graph command starts from the **original committed** `workspace.blood`
and its literal member patterns, not a user-provided dependency plan.
It discovers unique member package names, strictly validates every selected
manifest (explicit `caps: []`; name, version, literal batches, and
`Dep { name: "..." }` local edges only), builds a dependency-first graph
with cycle/missing/collision checks, and stages every selected original
regular committed blob and manifest byte-for-byte (including non-Blood
documentation). Unselected package metadata is used only for name discovery;
unsupported fields, entry points, dependencies outside the declared local
workspace, FFI/capabilities or native-source/artifact files in a selected
package are refused. Literal member components support `*` and `?` without
crossing directory separators; unimplemented patterns refuse rather than
broaden package selection.

Build the graph-capable Blood stage package as above. Invoke with explicit
digest-pinned local tools:

```sh
blood2rs-stage --graph /abs/pinned-repo <revision> plugin.host \
  /abs/git <git-sha256> /abs/blood <blood-sha256> /abs/new-graph-stage
```

One actual complete official offline check must cover **exactly** all
selected packages with no diagnostics and valid checked bindings. The
successful new stage writes `receipt.json` containing dependency order,
crate mapping, direct/transitive declared dependencies, all original-file
SHA-256, original package manifests and workspace identities, actual checked
packages/bindings, raw checker stdout/stderr SHA and exit status. Both
the Blood workspace digest and all staged regular-file digest are
recomputed after the check. A refused graph retains failure evidence
rather than writing a successful receipt. `blood_files` includes the selected
original package manifests, while `original_file_count` includes other
regular selected package files. This is staging/typechecking only; it
does not build the application, execute tests or convert a Rust crate.
External dependencies and host/native/FFI workspace routes remain separate.

### Actual pure graph proof and validation-only importer

Pinned Switchblade v0.1.25: the original workspace declares 14 local
members. Native graph `plugin.host` selected bwasm -> plugin -> plugin.host
in dependency order, with 46 original regular files (41 Blood source files,
3 package manifests, 2 documentation files). The previous seven-scope
verified baseline's full graph plan, direct/transitive edges, exact 46
original-file hashes, checked packages, compiler bindings, and original
oracle workspace digest all match. One fresh official offline compiler
check returned clean. A second fresh graph invocation exercised the
validation-only `native_graph_import.py` adapter, which independently
audits the reported graph order/edges, literal selected package manifests,
committed-file and workspace digests, full raw checker result, and copied
stage while making no Python dependency resolution decisions.

A pure original ui_authority leaf also checked with its five exact original
files. The actual normal Switchblade host graph is deliberately refused
before compiler invocation in this pure graph route (entry/capability
configuration is not an approved pure graph). Neither case executes an app
or tests. These receipts do not expand the previously verified Rust runtime
test coverage.

The adapter's fresh invocation entry is
`prepare_native_graph(out, source, revision, root_package, compiler, stage_exe,
receipt, *, git=None) -> (plan, original_file_bytes)`. It creates
`out/native-graph` with raw native proof and copies the validated stage to
`out/pinned`, returning the legacy graph generation inputs. Never adopt
arbitrary external graph JSON as an execution receipt.

Actual synthetic CLI tests (pinned local Git/official Blood) include cycles,
unresolved dependencies, native and capability/FFI gates, malformed member
metadata, duplicate/crate collisions, linked sources, dirty checkout
isolation, and preserved raw official compiler refusal:

```sh
python3 scripts/blood2rs/native/stage/test_graph.py --exe /abs/blood2rs-stage \
  --git /abs/git --blood /abs/blood --work /abs/new-graph-tests
```

## Complete original workspace, check only

`--workspace-check` is a separate opt-in from `--graph` and slice
translation. It stages **every regular committed blob** (including original
workspace/package manifests, package.lock, and native/documentation assets)
from the requested Git revision. Files are copied as regular non-executables;
the complete original Git mode map is recorded. No Rust is emitted, no
package entry or original test is run, and no application or FFI library is
linked/executed. Native/host-bearing declarations are merely inputs to the
official offline type checker. A complete workspace check is not evidence of
whole-program Rust translation or runtime compatibility.

For currently supported external dependencies, the offline provider must
be the exact official Blood v0.0.28 source commit
`c3b7430d145ebedb7248e0b92a86780d14c8c211`. Other providers/pins and
unsupported lock grammar fail closed. The checked native archive route is
currently Linux x86-64 and `tar.gz` only. This limitation is independent of
the ordinary pure graph or slice routes, which reject selected FFI/host
capability packages (rather than pretending to port them).

Supply a small local archive index, mapping each selected manifest's SHA-256
to its already obtained exact compressed file and trusted unpacked slot,
using absolute paths. For Switchblade v0.1.25 (2398cb866bc79787ecbebb255540b96c3591e1c4),
the exact Linux x64 archive previously obtained via the official package
process is pinned by the committed `pkg/crypto/awslc/package.blood` provider
manifest:

```json
{
  "version": 1,
  "archives": [
    {
      "sha256": "eca8d3abe9fdde789e2a13c6585b7289cbd0a63378c9756216a3efc41cf80597",
      "archive": "/absolute/local/awslc-5.19.0-1-linux-x64.tar.gz",
      "slot": "/absolute/local/trusted/pkg-cache/native/eca8d3abe9fdde789e2a13c6585b7289cbd0a63378c9756216a3efc41cf80597"
    }
  ]
}
```

Use `{"version":1,"archives":[]}` where no committed package manifest
declares an applicable native archive. The index supplies **locations only**;
it cannot establish the expected digest, provider or package identity.
The Blood implementation projects the actual pinned local + provider
manifests and lock. It verifies the archive SHA-256 and bounded gzip/USTAR
payload independently, accepting timestamp-only PAX metadata, refusing
other overrides, links, missing/extra files, and mismatched bytes. The
trusted extracted slot must match the entire verified archive plus the
original install marker. Only those exact verified files enter the new
private cache. There is no native archive download or extraction command
and no invocation of an archive member.

For a local official Blood source checkout and binary, a built stage
executable, and an already obtained archive/index, run:

```sh
REV=2398cb866bc79787ecbebb255540b96c3591e1c4
BLOOD_PIN=c3b7430d145ebedb7248e0b92a86780d14c8c211
GIT=$(command -v git)
# These must be explicit absolute, regular, no-symlink locations.
# $REPO is the original Switchblade checkout at $REV; $PROVIDER is Blood at $BLOOD_PIN.
# $BLOOD is the pinned official binary, $STAGE is this built stage executable.
# $INDEX is the archive index JSON above, $OUT is a new isolated output directory.
"$STAGE" --workspace-check "$REPO" "$REV" switchblade "$PROVIDER" "$BLOOD_PIN" \
  "$INDEX" "$(sha256sum "$INDEX" | cut -d' ' -f1)" \
  "$GIT" "$(sha256sum "$GIT" | cut -d' ' -f1)" \
  "$BLOOD" "$(sha256sum "$BLOOD" | cut -d' ' -f1)" "$OUT"
```

The operation derives the official mirror cache key in Blood using the
release's BLAKE3 domain and creates a **fresh local**, no-hardlink mirror
of the exact trusted provider checkout. It compares the actual locked
provider manifests; no network fetch or old arbitrary Git cache reuse
occurs. The official compiler `pkg fetch --offline` and
`pkg fetch --offline --frozen` must both resolve the exact lock
name/version/revision/hash/path/FFI grant set without changing the original
lock or stage. The official `check --offline --all-errors --json` must
succeed with exactly the union of all declared local and locked packages,
zero diagnostics, and a valid binding digest/definition count. A final
frozen offline resolution and all committed input/cache hashes are checked
again afterwards. If no original lock exists, the no-external-dependency
case is checked without inventing a new lock or claiming a frozen fetch.

Raw artifacts include `start.json` (not checked), `inputs.json` (original
file SHA-256/mode map, graph, workspace and lock identities), `pinned/`,
`native-slots.json`, `fetch*.json` and `.stderr` (where applicable),
`workspace-check.json` + `.stderr`, and `receipt.json` only after the
complete gate. All native CLI outputs must lie outside the immutable source
checkout and explicit toolchain inputs. An unsupported input or compiler
failure never emits a checked success receipt.

`native_workspace_import.prepare_native_workspace` is an optional standalone
Python validation/copy API for this opt-in; the normal native workflow does
not depend on it. This section describes the API, not an additional
`target.py` CLI dispatch. It invokes the provided
Blood executable itself, independently reconciles exact original Git blobs,
reported metadata, raw official checker and frozen receipts, archive bytes
and trusted/private cache hashes, and copies the verified committed source
layout to a fresh destination. It makes no Python dependency-selection
decision and accepts no arbitrary external receipt import. The native
package cache stays under `native-workspace/pkgs/` and the raw native proof
under `native-workspace/`.

Re-run the actual native synthetic workspace and prior native stage/graph
regression tests:

```sh
python3 test_workspace.py --exe "$STAGE" --blood "$BLOOD" --git "$GIT" \
  --provider "$PROVIDER" --work "$NEW_TEST_DIR" --actual-archive-index "$INDEX"
python3 test_graph.py --exe "$STAGE" --blood "$BLOOD" --git "$GIT" --work "$NEW_GRAPH_TEST_DIR"
python3 test_replay.py --exe "$STAGE" --blood "$BLOOD" --git "$GIT" \
  --reader "$SYNTAX_READER" --work "$NEW_STAGE_TEST_DIR"
```

`workspace_parity.py` compares independently validated actual native
workspace output against the preserved prior Python original-workspace
check. It requires exact original committed files/metadata/lock, package
and archive identities, official clean checked-package set, binding digest
and definition count; resource usage and raw compiler receipt timing/state
fields are separately observational. It does not run any new compiler or
runtime.

```sh
python3 workspace_parity.py --native "$OUT" --prior "$PRIOR_PYTHON_CHECK" \
  --source "$REPO" --provider "$PROVIDER" --archive-index "$INDEX" \
  --git "$GIT" --blood "$BLOOD" --exe "$STAGE" --revision "$REV" --entry switchblade
```

### Real complete original Switchblade check evidence

The original, unchanged Switchblade v0.1.25 workspace at
`2398cb866bc79787ecbebb255540b96c3591e1c4` passed the Blood-native
`--workspace-check` gate on the pinned official Blood v0.0.28 compiler
(`c3b7430d145ebedb7248e0b92a86780d14c8c211`):

- All 1,586 original committed regular blobs (964 Blood files) retained
  their exact bytes, with the original Git mode map independently audited.
- All 16 packages (14 declared local + 2 locked) were checked:
  20,576 checked definitions, zero diagnostics, no unresolved declared
  dependency. Binding identity:
  `a8baeff50d9e6ed46268287d92e6d24854d2750e0aabc2036139fd1c6c869a97`.
- Original workspace digest:
  `73a704069dbae17c4ffa41dc9f6affe6acb0b31bfd1dc5043742bb6131ad37bb`;
  original lock digest:
  `e0fa796c0cc0ad9cc6cf2960daabc284f2b19b4cb06f86d9424d8c8af159bcd5`.
- The actual pinned archive's entire verified unpacked set (102 payload
  files + 1 original install marker) matched the trusted and new private
  caches; canonical file-hash digest:
  `3e30f5c0116f39a0e45e9646509e2b4fb88aff4c64e106ace54610489d7fe7fb`.
- Actual official offline fetch, frozen fetch and final frozen fetch all
  succeeded without modifying the original lock. First two raw fetch
  receipts are byte-identical to the prior Python original-workspace gate.
- The independent original-workspace parity verifier passed all 17
  assertions against that previously executed official checker. Original
  package metadata, file/lock/archive identities, checked package list,
  definitions and bindings all agreed; stable observed compiler query
  receipts (answers/head/evaluated/roots/causes/records/pages/producers)
  also matched. Resource usage is reported separately.

The initial run under a 1,638 MiB address-space limit failed in the
official compiler's own arena allocation, after successful exact staging
and frozen dependency preparation. It emitted no checked success
receipt. The retained fresh 2,662 MiB-address-space-limited rerun
succeeded (peak reported RSS 1,410,621,440 bytes). These are distinct
runs, not a suppressed diagnostic. Source/lock/verified archive inputs
and raw failed/success evidence are preserved.

This verifies the original complete **Blood check-only** input and
dependency closure, not translation of all its packages or any Rust or
application/host/FFI runtime behavior.

## Native raw Git transport: bounded streaming

The independently built Git transport passed official source check and native build; all five actual synthetic differential/protocol controls passed (including SHA-1 and SHA-256 raw blob identity, 11 malformed reply refusals, and actual compiler status parity). Original Switchblade Spring and Matcher native staging differential gates also passed; the whole-original-workspace batch transport has synthetic coverage only.

The raw input transport has a shared Blood-native `git_blob_batch.blood`
implementation for catalog snapshots, selected pure graphs and whole
original-workspace staging. This is a transport-only change: dependency
selection, original metadata, source coordinates/masks, package manifests,
compiler invocation and receipt schemas are unchanged. Small manifest
lookups may still use a direct local `git cat-file blob <oid>`; the bulk
reader uses exactly one `git cat-file --batch` child per transport operation.

The implementation follows the pinned Blood compiler's existing
`compiler/drive/pkg_git/tree.blood` batch protocol. It sends one outstanding
exact OID at a time; validates the returned OID/type/decimal size and header
framing before allocation; enforces the original per-blob, total-expanded
bytes, entry count and UTF-8 source limits; streams bounded chunks; requires
the exact payload delimiter and EOF; and recomputes Git's canonical blob
object identity for both SHA-1 and SHA-256 repositories. It uses the explicit
digest-pinned local Git executable and existing restricted no-replace/no-lazy
fetch/no-network environment. No export filters, checkout or `git archive`
are used. A linear `PipeChild` is always reaped on success or aborted on any
refusal, with explicit process/idle timeouts. No success receipt may be
emitted after a malformed/missing/nonregular object response.

Build the new executable separately from the preserved previous per-blob
reader. The synthetic proof exercises SHA-1 and SHA-256 original trees,
dirty working-tree overlays, binary NUL/invalid-UTF8/empty/multi-chunk/
duplicate-OID blobs, catalog/test-selection fixed points, pure package
graphs, actual child-count comparison, and rejection of deliberately
malformed replies from a confined **local** protocol fixture. It requires
the old and new compiler/status/stage byte identities to agree. No
application or original test runtime is executed.

```sh
python3 test_git_blob_batch.py --exe "$NEW_STAGE" --old "$OLD_STAGE" \
  --git "$GIT" --blood "$BLOOD" --reader "$SYNTAX_READER" --provider "$PROVIDER" \
  --work "$NEW_TEST_DIR"
```

For an actual original scope, reuse the exact prior compiler syntax reader,
source revision, and target specification (for example Matcher). A new
native `--prepare` invocation must independently index and close original
sources with the new reader. The comparator does **not** choose
dependencies or obtain compiler output; it audits the already-executed old
and new catalog/stage evidence:

```sh
"$NEW_STAGE" --prepare "$TARGET" "$(sha256sum "$TARGET" | cut -d' ' -f1)" \
   "$REPO" "$GIT" "$(sha256sum "$GIT" | cut -d' ' -f1)" \
   "$SYNTAX_READER" "$(sha256sum "$SYNTAX_READER" | cut -d' ' -f1)" \
   "$BLOOD" "$(sha256sum "$BLOOD" | cut -d' ' -f1)" "$NEW_NATIVE_PREP"
python3 blob_batch_parity.py --mode slice \
  --old "$OLD_LIVE_STAGE" --old-catalog "$OLD_CATALOG" \
  --new "$NEW_NATIVE_PREP/stage" --new-catalog "$NEW_NATIVE_PREP/index/catalog.json"
```

`--mode graph` and `--mode full` audit their corresponding old/new executed
stage directories. Reports compare stable original source/stage/manifest/
lock/package/test/check semantics; raw compiler performance/timing
observations are not made correctness conditions. The synthetic child-count
test measures process-launch reduction directly, not a claim about whole
compiler elapsed-time speedup. On a 10-original-blob synthetic full
workspace, the verified old/native child counts were 20 vs 11 total
Git processes (13 vs 3 individual blob reads, plus 0 vs 1 bulk batch).

### Actual original Spring and Matcher transport parity

The new batch reader independently prepared unchanged Switchblade
v0.1.25 (`2398cb866bc79787ecbebb255540b96c3591e1c4`) with the same pinned
official syntax reader and Blood compiler. Both established scope gates
passed all 17 strict transport-parity assertions:

| Scope | Original catalog files | Selected stage files | Official live checks |
| --- | ---: | ---: | ---: |
| Spring | 114 | 5 | 1 |
| Matcher | 729 | 3 | 2 |

The entire raw original catalog files themselves were byte-identical
(old/new Spring SHA-256
`953e041c10237a3659edd483b809a9d85facd3e7b75d508bd35b46b882d4502a`,
Matcher
`2ce8e7ba2123f1146cd480243faafbeebe6fe8bea47d1ad1ee62e141c7aaff98`).
Every original catalog file/metadata row/source byte, selected stage
byte/hash, dependency-addition round, test selection, and actual official
check status agreed. Matcher used the exact archived Git executable;
Spring's archived Git executable digest differed from the new environment
and that provenance-only difference was retained. A separately executed
old per-blob Spring stage with the same current Git executable then agreed
on all strict assertions, without silently relaxing the Git identity
condition.

These are old-scope staging parity reruns (843 catalog source files,
8 selected scope-file instances and 3 newly executed official checks),
not new translation or runtime-compatibility coverage. The separate
per-blob full-native original workspace check already verified all 16
packages/20,576 definitions; this batch transport's matching **complete
original workspace** query was not rerun here. Its whole-workspace blob
transport is separately covered by the actual synthetic SHA-1 and SHA-256
gates above.

## Combined native Stage and verification

The combined module includes all staged routes above, the exact v24
semantic producer and emitter identities, and hardened `--translate`
root/source/guard checks. It additionally provides:

- `--cargo-lock-provenance`: read-only strict Cargo.lock and Cargo metadata
  graph/identity verification.
- `--cargo-check`: native receipt-driven creation and checking of a locked
  Rust library, with no tests or application execution.
- `--verify-paired`: read-only validation of genuine recorded original
  Blood/Rust test and allocation guard identities.
- `--test-paired`: fresh official original native tests and Rust library
  tests, with exact original source/test/name/call provenance checks.
- `--capability-projection`: syntax-only v25-to-v26 data crosswalk; it never
  grants permission, solves an Instance, links a provider or emits Rust.

See [the normal command and exact setup](DIRECT_CONVERSION.md),
[paired-test execution](PAIRED_TEST_EXECUTION.md), and
[recorded receipt validation](PAIRED_TEST_RECEIPTS.md).

The combined executable was officially typechecked (643 definitions,
zero diagnostics), built on Linux x86_64 with the pinned Blood 0.0.28,
and tested by the 132/132 uncached native pure unit tests (zero failed,
skipped or refused; no Process tests). Its reviewed ELF SHA-256 is
`77774b1d10d6a6777637dccf5118c0d9838d4a51c66edf5e75e491042d978032`.
All four archived paired receipts replayed exactly (67 original test
pairs, 82 allocation guards), and all 14 deliberately malformed local
receipt controls refused. Those replay results are distinct from any
new paired test executions. Eleven additional malformed actual CLI
config/identity/output cases also refused. The same confirmed executable
revalidated all four saved actual Cargo.lock/metadata provenance proofs
against the original Python oracle; six malformed inputs refused.

On that same combined ELF all 45 fresh external synthetic regression
cases passed (12 graph, 16 workspace including a pinned original archive
check-only fixture, 5 Git batch, 12 staging/replay). A fresh actual original
pure `plugin.host` graph check also passed: the same three dependency
packages and all 46 committed regular files, 1,583 checked definitions,
zero diagnostics, binding identity
`e2c33b1592285457808b3a34bc6220510ce9b4e6b7a0577f529075d8a22c0fc1`. Its normalized graph receipt matched the
prior executable except the checker executable identity; the official
checker output differed only in reported peak RSS.

The same ELF also executed the full new native original-source-to-Cargo-
checked paired-test workflow on all four pinned scopes. All four generated
Rust modules match v24 byte-for-byte; 469 declarations, 31 fresh official
staging checks, 67 new original Blood and 67 new Rust test passes, and 82
guard identities (scope counts). [Exact actual results and normal command](DIRECT_CONVERSION.md#actual-combined-four-scope-result).

The scope distinction is important: the real complete original workspace
`--workspace-check` 16-package/20,576-definition proof above was obtained
with the earlier per-blob Stage binary. The batch transport has actual
Spring/Matcher original-source parity and synthetic full-workspace parity.
Graph/check outputs are not Rust translation or host execution. The
combined route retains the original pure capability-free conversion
boundary; an original whole-app Instance/FFI/host path is not certified.

### Optional syntax capability projection

The v26 parser extension is a separately reviewed additive **source
syntax** projection. Build it only if needed for inspecting service,
layer, bundle and external declaration metadata; normal four-scope
translation stays on catalog-v25. The following example is relative to
this Stage package directory.

```sh
BLOOD_SYNTAX_PROJECTION=capability-v26 bash ../compiler/build_syntax_reader_from_combined.sh \
 "$BLOOD" "$PROVIDER" "$VERIFIED_V21_FULL_PATCH" "$NEW_V26_READER"
"$STAGE" --capability-projection "$EXACT_SOURCE" "$SOURCE_SHA" \
 "$V25_REPORT" "$V25_SHA" "$V26_REPORT" "$V26_SHA" "$RELATIVE_SOURCE_PATH" "$NEW_PROOF"
```

The verified v26 syntax-only ELF SHA-256 is
`bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b`.
The same verified combined Stage read-only gate reproduced all 20
original-file projection proofs and the synthetic probe exactly, compared
with the earlier independent verifier; five deliberate malformed inputs
refused. Read-only syntax projection proofs compare actual original rows
and byte ranges, not semantic bindings or approved execution.
