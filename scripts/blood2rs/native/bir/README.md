# Checked BIR Rust backend experiment

This is an independent route from the Surface/facts converter. It patches a **copy** of the pinned 0.0.28 compiler and runs the normal check, instance selection and link close. The hook at the bankless `--emit-ir` emission point substitutes a Rust writer, not a wrapper or a mixed Rust/LLVM executable. It never uses the Python converter or emits an unsupported operation as a stub. Plain invocations of the patched compiler retain the upstream emission path.

Build and use from a fresh scratch directory; on the shared Mac run both commands through `~/.cache/b2r/bin/heavy`:

```sh
./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
# For inputs without a local std/ member, make a sysroot sealed by this compiler:
(cd "$SCRATCH/compiler/src" && ../blood-bir build --offline --std-store "$SCRATCH/std-store")
# From a private copy of the input Blood workspace:
BLOOD_STD_STORE="$SCRATCH/std-store" /path/to/convert.sh \
  "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/rust"
```

The conversion command writes `main.rs` and compiles it with `rustc` into `program` if conversion succeeds. The executable contains no fallback to Blood; `main.rs` is the source that was compiled, not an edited or postprocessed copy. Use a fresh output directory. On the shared host, set `BLOOD_BIR_HEAVY=~/.cache/b2r/bin/heavy` for the wrappers so each compile step acquires its own slot. Do not also wrap the entire test or conversion command. To run the paired probes and refusal controls:

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/tests"
```

## Whole-close coverage

```sh
/path/to/inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
```

`coverage.json` counts every closed function, including implicit std/runtime units. Each blocker has a distinct-unit count, a count of units with only that blocker, and a source example. `local_ready` considers each body alone; `linked_ready` also removes every transitive caller of a refused body. `fragment` compiles those dependency-closed units as a Rust library, never as a partial executable. It does not imply that the entry or the original program's native link inputs are supported. Omit `fragment` for the audit only. The wrapper uses `jq` to sort the raw report by isolated blockers.

## Lowering areas

- `driver.patch`, `lower_checked`, `lower_layout_bridge`, `lower_types`, `lower_scalar_ops`, `lower_constants`, `lower_inventory` (`bir`): checked link admission, shared frame, compiler-layout tables, value construction/extraction, and coverage.
- `lower_places`, `lower_ownership`, `lower_text`, `lower_buffers` (`birplaces`): address projection, loans and inout, explicit BIR take/drop and cleanup, byte/text/buffer operations.
- `lower_calls`, `lower_failures`, `lower_traps`, `lower_entry` (`bircalls`): internal call ABI, closed provider calls, closures, failure routing, and trap/entry behavior.
- `lower_host`, `lower_ffi` (`birhost`): runtime and host ops, atomics/threads/TLS, C ABI and callbacks, original native sources and link inputs.
- Wrapper and corpus (`birapp`): reproducible whole-application coverage, compile measurements, paired runs and conversion integration.

## Shared physical representation contract

This is the target contract for the physical-storage backend; the initial scalar prototype below does not yet implement it for memory-bearing units.

Translate solved BIR; do not infer Rust lifetimes. Every runtime value is `Copy` and has the compiler's target size, alignment and byte layout. A Rust bit copy is not a Blood clone or retain. Only the BIR ownership plan may cause a semantic take, retain or drop. Use compiler layout queries for offsets, including reordered fields, packed variants, and niches. Never use a guessed Rust field offset or Rust enum ABI. Internal Rust calling conventions are independent of the C ABI; use the compiler's actual C plan at external boundaries (equal byte layout alone does not prove equal by-value calling conventions).

- Layout bridge (`blood.link`): `RustLayoutBuilder.new(nominals)`, `.unit(link_unit, function)`, `.constant(const_slice)`, `.finish()`. The result has a global `BirModule` and row-to-`LayoutId` map; `RustUnitTypes.types` maps a local BIR type id to that module's type id. Preserve local instruction IDs and source origins. Use a target `compiler.AbiMemo` with this module, not one memo across different modules.
- Runtime boundary (`native/bir/rt`): agree on `rt::P<T>` for thin typed raw addresses and `rt::Slot<T>` for addressed frame storage. `P` exposes construction from a live slot, typed byte projection, load/store, and explicit `expose_address`/`from_address` address-word conversion. Field access must support unaligned checked layouts. `Slot` starts uninitialized; taking clears the logical slot rather than inventing a zero value. Share the runtime header types for slice/pair-view (`ptr`, `len`), `str`/`buf` (`ptr`, `len`, `cap`), and function/closure (`code`, `env`). Ownership and loan proofs belong to the checked program, not to Rust references or Rust `Drop`.
- The runtime API is internal to generated checked programs. It is as safe as the Blood backend and its compiler/FFI contracts, not a safe general-purpose Rust pointer API. Put all raw operations in the runtime crate, each with its compiler guarantee stated in a `// SAFETY:` comment. Generated Rust contains no `unsafe` operations. Refuse missing or contradictory layout/ownership facts and any operation without a rule. Mode `fragment` deliberately measures a library subset; it is not complete-program conversion.

## Initial rules and limits

The initial domain is non-owning scalar/unit values, plain local places, control flow, and direct closed calls with scalar arguments/results. A Rust `Option` local represents a BIR register or slot across the basic-block dispatch; no default value is fabricated for an uninitialized slot. Rust function identifiers come from the closed unit row and a sanitized compiler label; comments retain the original labels and source positions. Direct callees are followed through resolved refs; implicit native runtime units are not lowered merely because the original backend linked them. No view clones are emitted. Generated Rust forbids `unsafe` and calls the reviewed runtime for explicit BIR byte-memory operations. This is only as memory-safe as the checked Blood compiler and trusted Blood runtime code, not idiomatic memory-safe Rust.

Scalar C calls use the closed `CSignature`. For executable host builds, Blood's native object emitter compiles package C/ObjC inputs with their original flags and headers; the Rust link consumes those objects, archives, libraries, and frameworks in package order. The converter does not translate those inputs. `tests_host.sh` and `tests_native.sh` exercise the memory and native boundaries, respectively.

This is not an implementation of all closed BIR. It refuses unimplemented types, bound or inout places, effects, special entry ABIs, and failure- or arena-bearing functions. It does not yet provide runtime heap ownership, general borrowing and drop order, general C/ObjC marshalling and exports, threading, or uncaught failure behavior. Checked operation tests must compare native diagnostics as well as status, not only that both programs stop. The source positions available here are the compiler's `UnitSource` line/column entries; synthetic locations are reported as such.
