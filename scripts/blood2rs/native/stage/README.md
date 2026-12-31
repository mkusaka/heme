# Blood dependency staging (experimental)

Separate package from the native Rust emitter. The existing Python
`target.py` and its checked dependency closure remain the default and
comparison oracle. No original upstream sources are changed.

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

Build from this directory with the pinned official Blood v0.0.28:

```sh
blood check --offline --all-errors
blood build --offline --dev -o /tmp/blood2rs-stage
```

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
byte/hash verification is not an independent parser proof. The stage
does not yet replace Git snapshot or syntax indexing. Host/FFI, general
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
