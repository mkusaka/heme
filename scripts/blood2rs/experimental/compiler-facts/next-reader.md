# Next semantic-reader increments (design notes, not verified)

The current patch is pinned to Blood v0.0.28. The following are additional
implementation points, identified in that compiler's source. They are not
claims of current reader coverage or Rust equivalence.

## Multi-file, one query session

`compiler/drive/session/prepare_readonly.blood:412,424,668` already accepts
`check_paths: Option<Set<str>>` and constructs roots for the selected set.
A batch driver can validate a JSON manifest containing normalized relative
paths and input hashes, construct the set of all absolute/relative path
pairs, and prepare/check this union once. Reuse the single `Qv2Read`,
`QuerySession`, `ImportSites`, and `QueryDiagNameCache`; bucket DefEntry
by selected file instead of rescanning all entries per file. Stream one
JSONL report for each requested file; only accept the entire batch after
the process exits zero, all requested paths and digests are returned once,
and the full workspace/patch/tool hash still matches. Type/ownership data
is never inferred from an absent report.

`compiler/drive/lsp/implicit.blood:175-194` uses `QuerySession.output_nocache`
for the existing TypedCore to avoid retaining unpacked objects in the
decoded-object cache while keeping verified block cache sharing. Use the
same path for large per-member projections. Measure time/RSS/receipt
coverage on growing batches; the 914-file application must not be
assumed safe to load in one simultaneous check.

## Definitions with no executable body

The producer currently needs at least one mapped expression/call for
a selected file. This is too narrow for a struct/enum/trait-only file.
`FrontTypesAnswer.Header` in `compiler/query/stage/sig/wire.blood:48`
and the corresponding compiler contract row can distinguish a real
checked header-only declaration from unavailable body data. Add a
per-matched-definition receipt (kind/header vs typed vs complete
Access), permit a valid empty expression list only when every requested
definition has verified header/body classification, and require a
complete body for any translated executable function. Header-only is
not a successful ownership check; intrinsically bodyless and foreign
entries also need explicit semantics rather than fabricated code.

## Exact source source ranges

An ItemAnchor can describe the start of a source owner while the
stored item text is synthetic. `compiler/ingest/frozen_bind/unit_bind.blood:609`
gives derive stubs their parent's anchor; `derive_claims_tests.blood:3337`
verifies this for primary/expanded/detached derives. The current
`references[].status = "item_anchor"` denotes stored compiler
provenance, not a guaranteed exactly matching original declaration.
Before allowing source slicing, verify that the stored suffix after
the synthetic namespace prefix matches the original bytes at that anchor
(e.g., record its SHA256 and validate on the immutable workspace).
Do not treat a synthetic derived-impl end as source. Leave the source
range unavailable/derived-owner-only if it cannot be matched; dependency
name and witness provenance remain useful independently. The closure
selector should use the strict original-source AST declaration range.

## Nested closures, real function references, and trait contracts

`compiler/check/call/closure/adapt.blood:396,419` lowers a stored named
function to a zero-capture closure adapter with an inner checked
call. The IR Scalar.QuoteDef is a metaprogramming handle, not that
stored function pointer. Record the resolved target at the actual
named-function materialization call, remap that target with the existing
closing-slot remapper, and keep explicit closure identity. Recursively
project each typed `CfgClosure.body` under a distinct body ID as the
compiler's LSP already traverses nested graphs in
`compiler/drive/lsp/implicit.blood:620`. Do not mark an unexported
closure as having solved lifetime information merely because the outer
CFG is solved. Aggregate "no_graph_op" coverage across all typed graphs
of a definition, not once per nested graph. Trait/service member error
rows originate in the actual `SigOp.fails` contract; resolve them with
the same slot metadata used by ordinary calls.

## Safe ownership identity

`compiler/cfg/cfg.blood:36-45` defines the real Place root and steps:
Local, Temp, Arena; Field, VariantField, Element(index temp), Deref,
UnionField. Export typed projection path, whole-local boolean
(`Root.Local` and no steps), and exact checked graph body identity.
Associate each release/loan/drop/use with its own Access graph body,
never with a shared op number from TypedCore. The current sidecar
provides release, place, local, transient, lent, and changes evidence;
this is not sufficient alone for a Rust ownership/move optimization.
No permissive move rule should be enabled before a concrete local is
proven owned and unaliased and the actual lifetime/consumption is
checked in the produced Rust.
