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

The conversion command writes `main.rs` and compiles it with `rustc` into `program` if conversion succeeds. The executable contains no fallback to Blood; `main.rs` is the source that was compiled, not an edited or postprocessed copy. Use a fresh output directory. To run the paired probes and refusal controls:

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/tests"
```

## Whole-close coverage

```sh
/path/to/inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
```

`coverage.json` counts every closed function, including implicit std/runtime units. Each blocker has a distinct-unit count, a count of units with only that blocker, and a source example. `local_ready` considers each body alone; `linked_ready` also removes every transitive caller of a refused body. `fragment` compiles those dependency-closed units as a Rust library, never as a partial executable. It does not imply that the entry or the original program's native link inputs are supported. Omit `fragment` for the audit only. The wrapper uses `jq` to sort the raw report by isolated blockers.

## Ownership of lowering areas

- `driver.patch` and `lower_checked.blood`: compiler admission, closed bundle, source locations, Rust function assembly, and the block loop. Keep new lowering out of the hook.
- `lower_inventory.blood`: whole-close coverage using the real backend rules. Changes to emission should keep audit and fragment eligibility in sync.
- Extension files: `lower_types` / layout, `lower_scalar_ops`, `lower_places` / ownership, `lower_text` / buffers, `lower_calls` / failures, `lower_host`, and `lower_ffi`. The initial scalar rules are in `lower_checked`; move each area out as it grows. Keep platform/ABI `unsafe` in the reviewed `rt/` crate, never in generated files.

## Initial rules and limits

The initial domain is non-owning scalar/unit values, plain local places, control flow, and direct closed calls with scalar arguments/results. A Rust `Option` local represents a BIR register or slot across the basic-block dispatch; no default value is fabricated for an uninitialized slot. Rust function identifiers come from the closed unit row and a sanitized compiler label; comments retain the original labels and source positions. Direct callees are followed through resolved refs; implicit native runtime units are not lowered merely because the original backend linked them. No view clones are emitted. Generated Rust forbids `unsafe` and calls the reviewed runtime for explicit BIR byte-memory operations. This is only as memory-safe as the checked Blood compiler and trusted Blood runtime code, not idiomatic memory-safe Rust.

Scalar C calls use the closed `CSignature`. For executable host builds, Blood's native object emitter compiles package C/ObjC inputs with their original flags and headers; the Rust link consumes those objects, archives, libraries, and frameworks in package order. The converter does not translate those inputs. `tests_host.sh` and `tests_native.sh` exercise the memory and native boundaries, respectively.

This is not an implementation of all closed BIR. It refuses unimplemented types, bound or inout places, effects, special entry ABIs, and failure- or arena-bearing functions. It does not yet provide runtime heap ownership, general borrowing and drop order, general C/ObjC marshalling and exports, threading, or uncaught failure behavior. Checked operation tests must compare native diagnostics as well as status, not only that both programs stop. The source positions available here are the compiler's `UnitSource` line/column entries; synthetic locations are reported as such.
