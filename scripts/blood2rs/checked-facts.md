# Checked compiler facts (opt-in, schema 2)

Blood's checker already knows the result type and the resolved operations
of a source expression. Repeating overload, trait, and ownership
resolution in the translator is error prone. These optional reports
retain the compiler's actual information before lowering erases it. They
are *input evidence*, not Rust, and they are not an equivalence proof.

The older hbench experiment under [experimental/compiler-facts](experimental/compiler-facts/)
keeps its original version-1 report and historical emitter patch. Do not
apply that historical emitter patch to this implementation. The pinned
Blood revision is recorded in [conformance/upstream.toml](../../conformance/upstream.toml).
The extended reader retains its version-1 calls/bodies envelope and
adds schema-2 expression, declaration, and reference records. The actual
schema-2 reader was selfbuilt using the exact pinned source and
[compiler-v2.patch](experimental/compiler-facts/compiler-v2.patch), and
successfully read two unmodified Switchblade Spring files and two compiler
probe files. See the [wire specification](experimental/compiler-facts/schema-v2.md)
and [actual measurements](experimental/compiler-facts/reader-results-v2.txt).
The v1 patch is separate; the v2 patch is applied directly to the pinned
Blood checkout, not on top of v1. The independently selfbuilt
[v2.1 patch](experimental/compiler-facts/compiler-v2.1.patch) is also a full
patch against that same pin. See [its schema and reproduction](experimental/compiler-facts/schema-v2.1.md).
It retains the six existing semantic tables across all five actual
Spring files, and adds separate checked branch receipts.

## Match the checked source, not a spelling

- Source file names and half-open ranges are relative paths and UTF-8 byte
  offsets. The parser supplies original offsets, including the compiler's
  convention for parenthesized expressions. Synthetic or transformed
  nodes without a known origin cannot acquire facts. Original node
  identities and syntactic fields are captured before legacy callback and
  platform rewrites; changed or copied nodes cannot borrow offsets.
- The schema and exact compiler revision must agree. Each report binds
  the staged bytes of its input file. Reports from the external-target
  driver additionally bind the staged workspace sources, manifests, and
  lockfile. Source-identical but dependency-stale reports are rejected.
  Patch and executable SHA-256 values can also be checked against the
  local bytes. Digests document identity and freshness, not authenticity:
  use only reports from the trusted, pinned compiler.
- The type of an elaborated source expression result
  (expression_value) is distinct from the type of an intermediate CFG
  operation sharing its source range. Report phase, body identity,
  expression ID, operation and value identity distinguish those records.
  Actual checker revisits may repeat identical expression_value records:
  those exact duplicates are counted and deduplicated for lookup only.
  Different payloads under the same identity, repeated CFG operation
  identities, and ambiguous types are not accepted as a unique match.
  A source expression with no graph operation, a non-value operation, or
  a type that the compiler cannot spell cannot become a type hint.
- Schema 2 revision 1 adds conditions[] with the actual branch checker
  result, not an invented value ID or CFG operation. The consumer binds
  each receipt to the same typed source expression identity, original AST
  occurrence, caller and reviewed short-circuit or pattern rule. It
  independently records branch consumption; contradictory or ambiguous
  receipts are refused in strict mode. This never makes a materialized
  scalar, inferred ownership move or reachability claim.
- A checked call/intrinsic may contain the resolved definition, argument
  and result types, binder conventions, failures, and compiler access
  facts. A trait operation includes its trait/member and evidence. These
  agree only for the exact checked source. The report also retains
  references and checked body loan/drop records; absent information is
  not proof of no loans, effects, or failures.

## Use

For external targets, use the driver documented in
[targets/README.md](targets/README.md) with its explicit exporter and
adapter patch options. It runs the exporter in the disposable staged
workspace and joins the report to the same bytes supplied to gen.py.

For an existing generation, the optional environment variables are:

- B2R_CHECKED_FACTS: a schema-2 JSON file, or directory of one report per file.
- B2R_CHECKED_PATCH and B2R_CHECKED_EXPORTER: paths to the actual
  compiler patch and exporter executable, respectively; their digest
  must match the report when specified.
- B2R_FACTS_STRICT=1: requires the workspace digest and exact patch/image
  bytes, rejects ambiguous selected evidence, and requires useful
  evidence to be consumed. This is not a full-expression coverage switch.

External targets parse the selected source in strict mode, with a
distinct parser-cache identity from legacy rewriting. Synthetic nodes or
compiler expansion bodies without matching source ranges remain without
checked facts. Standalone legacy Heme generation without
B2R_CHECKED_FACTS does not load these reports.
Generator diagnostics are not considered proof of clean translation;
the external-target driver separately checks messages.txt, omitted.txt,
Cargo, and (when requested) both sets of original source tests.

## What currently reaches Rust

Source-defined scalar hints and concrete constructor types are propagated
through the existing emitter's type representation, rather than
interpolated into Rust source. A reviewed intrinsic rule handles the two
floating-point square-root widths. Direct, non-generic user free-function
calls can use the resolved callee and checked argument/result/failure
contract. A deliberately narrow concrete user trait route uses the exact
trait/member with an exact concrete impl witness, Copy receiver and view-only
scalar arguments; ineligible shapes remain on the ordinary path.

All other intrinsic, trait, generic, and complex ownership cases must be
added with individual semantic tests. A Blood read/view or a nearby drop
is not an authorization to turn it into an arbitrary Rust move. Do not
remove cloning, borrow, defer, or lifetime logic on the basis of a single
site's report.

checked-facts.json records source/site/record counts, unsupported and
ambiguous sites, unconsumed facts, exact matches, ground type and scalar
uses, resolved call / intrinsic / trait routes, and ownership guards. An
exact site may be unavailable to the emitter; an observed trait does not
necessarily enable the trait route. Compare those counters together with
the diagnostic files and both-language test executions, never on their
own.

Actual-input negative controls are reproducible with
`tests/check_real_reuse_negative.py` after a complete trusted
Spring `--export-only` run. The script creates fresh copied caches
only, deliberately changes dependency or report bytes, and separately
changes one checked sqrt argument type from f32 to f64 while refreshing
the cache digests. It invokes the real target CLI and requires all
three to fail before writing any generated Rust body. It never presents
those deliberately corrupted reports as compiler evidence.

The v2.1 detached export import is useful only with trusted reports from
the **same actual** reader, patch, compiler pin and immutable staged
workspace. It first checks the source with the official compiler, validates
the portable reports.json and all raw bytes, and then creates a normal
export-only receipt. It never labels the import as a fresh reader invocation.
The imported export can then be consumed by both the Python and Blood-native
pipelines. In the actual complete Spring run, all 39 nonmaterialized
condition sites were consumed with no ambiguity. The seven generated Rust
files matched the verified v2 output byte-for-byte, and both original
16-test suites passed through the strict target command.


`tests/check_v21_import_negative.py` additionally changes one actual
checked branch receipt's bool result to f32, refreshes the copied raw
report digest, and requires the real fresh-stage import CLI to refuse
before writing a native manifest or any Rust. The original report bundle
is unchanged. Such copied controls must not be reused as compiler data.


The additive [v2.2 batch transport](experimental/compiler-facts/schema-v2.2-batch.md)
keeps schema 2 revision 1 and the existing single-file reader behavior;
it checks the union of selected source files in one QuerySession. Use
`target.py --batch-reader --exporter ... --adapter-patch ...` for that
entry, not a separate guessed syntax/semantic generator. The complete
transport and workspace digests must pass before any manifest is
published.

The [canonical binding adapter](namespace-binding.md) validates actual
compiler typed-slot reference anchors independently of call-site byte
spans. The opt-in `--canonical-bindings` route captures those exact
original source proofs before rewrites and requires the actual emitted
declaration identity to match before the existing reviewed user call
or trait route can consume it. Other source-emitter cases remain
ordinary unproven routes; the proof is not a move authorization.
