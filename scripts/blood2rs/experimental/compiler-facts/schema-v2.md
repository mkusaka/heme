# Experimental compiler semantic sidecar, schema 2

This is an opt-in reader for Blood v0.0.28 source `c3b7430d145ebedb7248e0b92a86780d14c8c211`.
It is NOT part of stock Blood or the normal Heme generation path. The patch
adds source-coordinate projections to the compiler, not Rust source text.
Use a fresh isolated source/build/query directory. Do not reuse a database
from another compiler image; the patch adds a field to checked CFG wire data.

## Build and invoke

With official Blood 0.0.28, a compatible Clang/linker, and the exact pinned
Blood source tree:

```sh
./build-reader-v2.sh /path/to/pinned/blood /new/isolated/work \
  ./compiler-v2.patch
python3 run-v2.py --checkout /path/to/isolated/target \
  --file libs/ui/spring_tests.blood \
  --reader /new/isolated/work/blood-facts-v2 \
  --patch ./compiler-v2.patch --out /new/isolated/report --syntax
```

The checkout supplied to the reader must itself include a resolvable,
matching standard library and package/workspace manifests. The wrapper
sets `BLOOD_STD_STORE=0`, creates a private database/cache, verifies UTF-8
byte ranges and source identity, and adds the executable/patch SHA256.
Use one report per relative source path. A caller combining reports must
bind each to its complete staged workspace digest, not just the source
file hash. No project entrypoint is executed.

Native CLI:
```
blood-facts-v2 CHECKOUT_ROOT PRIVATE_DB RELATIVE_SOURCE_FILE [--syntax]
```
The optional `--syntax` mode projects the actual compiler's Surface AST
to a separate wire report, including expression/type/pattern IDs, children,
declaration structure and exact source identity. Unsupported syntax
appears explicitly as unsupported kinds. No source parser or Rust
semantics are synthesized in this step.

## Root fields

- `version: 1`, `schema: 2`, compiler pin, selected relative source path
  and source SHA256. The original `calls` and `bodies` fields retain the
  v1 direct-call subset and format.
- `expressions`: source coordinates; caller, graph body, expr_id, phase
  and optional graph op index; real op classification, type, and
  additional fields where meaningful. Graph operation indices, temps,
  places and use IDs are graph-local, not stable across phases.
- `declarations`: per concrete graph signature, params/locals with
  compiler type and binder, result/fail types, mapped span counters.
- `references`: checked contract slots, typed slots, type/link walk,
  explicit impl witness and folded dependencies. `file/start/end`
  (when available) are the REFERENCED declaration's item anchor, not
  the source occurrence. `provenance` preserves exactly which compiler
  record was inspected. Unavailable location is not guessed. A generated derive can inherit its source owner's anchor while storing a synthetic stub; this anchor is not proof of exact original declaration end. Slice using the strict original AST, not this location alone.
- `checked_bodies`: actual complete-solver loan/drop vectors in the
  checked CFG; not present for generic/bodyless/incomplete Access data.

## Expression facts and consumers

Rows sharing a source span are allowed and expected; a source expression
may have multiple CFG operations or type-coercion values. Prefer a unique
settled `expression_value` in `phase: typed` and check contradictions.
These are captured at the successful checker result boundary, then
retyped by the same type-table mapper as the executable graph.
`value_id`/ `value_body` identify the elaborated value, not the graph
op. `expected_ty` only comes from an actual check-mode expectation,
not surrounding-source heuristics.


Identical records can be repeated by multiple successful checker result boundaries (for example a let-tail and its enclosing expression). The actual Spring tests report contained 38 exact duplicate expression_value records and production contained 30. Preserve raw observations. A consumer may deduplicate only identical identity AND payload; contradictory payloads or types are ambiguity and must be refused.

Other row kinds include `read`, `fill`, `bind`, aggregates, `call`,
`intrinsic`, `literal`, `text`, `unary`, `binary`, `const`,
`quote_def` (compiler metaprogramming definition handle; not a stored function pointer), closure, assert and ownership scope markers.
`args` carry actual graph operands and type, convention/use/place/local/
temp data. Release, loan/transient/lent data are only available from
solved Access phase. They are compiler-local facts, NOT permission to
move an owned Rust value or remove a clone by themselves. An explicitly
absent release is distinct from "read". Intrinsic flags are registry
answers, not Rust overflow or FFI contracts. Trait/service members
and visible evidence paths describe compiler-resolved dispatch; not all
generic or nested implementation names can be spelled.

`status: exact` means the particular recorded result or operation has
a compiler type (for value rows); `non_value` means an operation has
no result; `type_unavailable` means the actual type could not be
spelled; `no_graph_op` flags a source expression without an exported
typed operation/value. None of these is a guess at a missing type.
`null` means unavailable/not applicable, distinct from an observed
empty vector `[]`. Treat unknown or conflicting facts as refusal,
not a fallback to guessed semantics. The consumer must check all of
source path, source SHA, compiler pin, patch identity and workspace
digest before use.

## Boundaries

This reader is a compiler inspection experiment, not a compiler port
or a proof of Rust semantic equivalence. It only exports selected
source definitions' compiler-reached information. Generic bodies,
nested closure graphs, special compiler-generated items, bodyless-only
files, cross-package definition spans and platform/service/FFI boundaries
can lack checked operation facts. An absent record is never proof a
dependency, failure, borrow, or side-effect is absent. Use the real
compiler check and the downstream Rust tests as separate gates.

## Pinned reproduction and unit gates

```sh
./reproduce-v2.sh /path/to/pinned/blood /path/to/pinned/switchblade \
  /path/to/build/blood-facts-v2 /new/evidence-work
python3 test-wrapper-v2.py -v
```

The reproduction stages the five exact Switchblade v0.1.25 pure UI
motion/spring sources from commit `2398cb866bc79787ecbebb255540b96c3591e1c4`
using `git show`, not copies committed to Heme. The synthetic package
and workspace manifests isolate those definitions and the matching
pinned std. Two synthetic probe source files check compiler support for
trait dispatch, mut/move/view calls, a stored function value and const,
UTF-8 interpolation and `std.f32.sqrt`. They are not Switchblade
conversion evidence. A stock official Blood 0.0.28 check of both probe
sources passed, independent of the patched reader.

All native reader stdout/stderr/exit codes are retained. The report
wrapper refuses changed dependency context, malformed/duplicate JSON,
source byte offset mismatch, or out-of-workspace declaration anchors,
and it emits no accepted report on a failed check. JSONL or batch
multi-file mode is a planned optimization, not implemented here.

The underlying pinned Blood compiler is MIT-licensed; see the existing
`LICENSE-BLOOD.txt` next to this patch.
