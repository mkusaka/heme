# Canonical call binding from checked Blood evidence

`namespace_binding.py` supplements the source namespace allocation and
`CheckedFacts` readers. It does **not** emit Rust, resolve trait implementations,
allow ownership transfers, or claim that every call can be translated.

Load before rewriting or flattening any original AST:

```python
bindings = NamespaceBindings.from_paths(
    plan, workspace, emitter_to_original_file, compiler_sha,
    {original_file: ReportInput(report_path, expected_report_sha256)},
    items=original_strict_ast_by_emitter_file,
    patch_file=exact_adapter_patch,
    exporter_file=exact_exporter_binary,
)
result = bindings.bind_call(
    emitter_file, explicit_call_node, item=original_containing_item,
    caller=compiler_canonical_caller,
)
if result.resolved:
    proof = result.receipt.binding  # CheckedBinding, with original target anchor
    target = result.receipt.target  # canonical Key, not a short-name inference
```

Expected report digests must come from the trusted compiler-export manifest.
The adapter reads the same verified bytes into strict `CheckedFacts` and its
own reference index. It verifies workspace dependencies, actual compiler
adapter/exporter artifact bytes, UTF-8 source bounds, and original strict AST
identity. References are indexed by report and caller-local typed slot, with
an exact *target item anchor*, never a use-site range. Leading docs are
permitted only when everything preceding the original declaration is trivia.
The canonical target declaration's kind, original shape and visibility must
agree with the source and namespace plan. A trait slot additionally needs the
exact original owner and ordered contract member. A compiler-inserted call at
a non-call source node is not eligible.

An explicit call must have one typed and one matching checked CFG operation,
the same caller/body/expr/op/slot/target and result type, a materialized source
expression record, and no contradictory legacy call record. The original
callee spelling is checked only as a conservative consistency condition after
the compiler identifies the canonical target; it never selects a declaration.
Changing the caller, any part of the original caller AST, or the node identity
invalidates the receipt. Keep a receipt obtained before a proven rewrite,
rather than pretending rewritten coordinates are original source facts.

The reader exposes `bindings.facts` for the ordinary existing emitter. The
initial binding validation does not inflate its consumption/usage audit.
Call receipts are immutable; unrecognized names, private-file mismatch,
ambiguous slots, unmaterialized expressions, local/dynamic/intrinsic calls
and unavailable/generated targets return explicit refusal statuses.
Unsupported caller declaration forms, unspecified package-default namespace
evidence and actual runtime trait/service dispatch are not inferred.

## Validation

`python3 tests/test_namespace_binding.py` checks the synthetic witness
contract (including tampered compiler/source/report/AST and private/trait
negative cases). Real compiler evidence is tested separately by the
read-only script:

```sh
python3 tests/replay_namespace_bindings.py \
  --workspace PINNED_STAGED_WORKSPACE \
  --manifest TRUSTED_NATIVE_REPORTS_JSON \
  --patch EXACT_COMPILER_ADAPTER_PATCH \
  --exporter EXACT_COMPILER_FACT_EXPORTER
```

The manifest is the producer's schema-1 portable report catalog. If the
manifest is stored outside the immutable evidence directory, specify
`--evidence-root`. A successful replay requires every native typed-call
identity targeting the chosen static plan to have an exact binding.
It reports outside-plan calls, local/implicit/unsupported calls separately,
and does not execute either the compiler binary or translated applications.

## Checked ordinary User-package siblings (opt-in)

Pinned Blood's private-name ingest gate permits certain same-package kin
siblings through the *unqualified* name index. The default
`NamespacePlan.checked()` same-file gate remains unchanged.
`NamespaceBindings.from_paths(..., allow_user_sibling_private=True)`
permits an additional receipt only when the actual checked call and
typed-slot target anchor are already proved, the target is an original
top-level plain explicitly private function, the written call is an
unqualified simple name, the lexical namespace is identical, and an
independent verified workspace/package manifest check establishes the
same literal declared package root and ordinary non-platform User realm.
Competing known same-package private owners, root globs, unknown metadata,
nested undeclared package roots, dotted companions, file-only/generated
targets, qualified calls and platform realms all refuse.

The immutable `receipt.sibling_private` records that extra proof, including
workspace/package manifest hashes and caller/target source digests.
Consume the checked `receipt.target` together with this proof. A
`CheckedBinding` alone still cannot authorize a sibling in the global
namespace plan. Do not broaden source-based lookup or infer a private
target from its spelling. The replay command supports the same explicit
`--allow-user-sibling-private` option; synthetic scope tests are not a
substitute for actual pinned checked compiler call receipts.
