# Independent native Surface budget projection gate

The pinned compiler's `SurfaceAttrArg { key: str, value: SurfaceExprId }`
is the authority. `compiler/syntax/parse/attr.blood` recognizes a key only
before a colon; the retired equals form is a positional assignment. The
projector must retain all raw arguments in source order, including unknown,
duplicate, positional and non-literal arguments. The declaration's raw
`attrs` sequence disambiguates repeated `@budget` attributes.

The additive version-1 wire field is:

    budget_args: [{ "key": "<actual key>", "value": <actual expression arena ID> }]

The field defaults to an empty array for old reports, but a budgeted
function's absent projection is **not** proof that its budget is zero.
Literal coordinates in an old report are candidates only; do not synthesize
explicit links from those positions.

`budget_projection.py` independently checks the original strict AST and
the exact source bytes, UTF-8 arg/member/declaration/body ranges, canonical
source owner from the compiler, source spelling, ordered key and actual
expression arena ID. Parenthesized literals use the widened source range
of the same Surface node and keep the original literal spelling. The
decimal limit validation follows pinned `resolve/items.blood`'s
`attr_decimal_u64` / `item_attr_u64_lit`: ASCII digits, optional internal
underscores, no radix/sign/suffix, checked u64 range.

Projection correctness and emission support are separate. The reviewed
native emitter subset is an ordinary function with one `@budget` and
exactly one decimal `max_heap_allocs`. Other correctly projected budgets
are explicit unsupported-policy receipts, not silently ignored or
misclassified as equivalent. This checker does not run allocation tests
or certify runtime behavior.

## Replay

```sh
python3 budget_projection.py \
  --workspace EXACT_STAGED_WORKSPACE \
  --manifest TRUSTED_REPORT_MANIFEST \
  --manifest-sha256 TRUSTED_MANIFEST_SHA256 \
  --syntax-reader EXACT_SYNTAX_EXPORTER
```

The supplied manifest binds expected report digests and the exact reader
image; the reader image is read only to hash its bytes. A missing budget
projection yields nonzero (including a legacy reader with matching literal
coordinates). For an updated reader, also pass `--prior-manifest`,
`--prior-manifest-sha256`, and `--prior-reader` to require every non-budget
Surface projection field and arena identity to remain unchanged.
`--evidence-root` and `--prior-evidence-root` are available when the manifest
is elsewhere. This tool does not execute either reader or application.

`tests/test_budget_projection.py` contains synthetic witness contract
tests; verify actual compiler-produced reports separately. The old verified
reader yields sixteen exact original budget-literal candidates, no
explicit argument linkage, so must refuse. The new producer must pass
all sixteen links without modifying any original Switchblade source.

`tests/verify_budget_reader_source.py` is a source-only audit of the pinned
budget-reader build recipe. It independently hashes the full prepared
compiler source inventory, prior exact reader source, patch/exporter
inputs, exact changed files and the byte-equivalent wire-patch revision.
It does not execute the build recipe or prove executable equivalence.
The exact hashes in that audit belong to the pinned compiler/reader build
in this milestone; advance them only with a verified producer update.
