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

The conversion command writes `main.rs` and sibling `main.rs.unit_*.rs` modules and compiles the crate with `rustc` into `program`. The executable contains no fallback to Blood; the emitted Rust is the source that was compiled, not an edited or postprocessed copy. Use a fresh output directory. An empty entry argument selects the package's default entry. To run the paired probes and refusal controls, or check the standalone corpus against its recorded Blood results:

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/tests"
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
```

Run each suite through `heavy`. The corpus runner tries every package, retains per-package conversion/replay logs, and returns nonzero on any refusal, build failure or behavioral mismatch. Optional package directory names select a subset.

## Whole-close coverage

```sh
/path/to/inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
```

`coverage.json` counts every closed function, including implicit std/runtime units. Each blocker has a distinct-unit count, a count of units with only that blocker, and a source example. `local_ready` considers each body alone; `linked_ready` also removes every transitive caller of a refused body. `fragment` writes the audit and the dependency-closed Rust modules from the same close, then compiles them as a Rust library, never as a partial executable. It does not imply that the entry or the original program's native link inputs are supported. Omit `fragment` for the audit only. The wrapper uses `jq` to sort the raw report by isolated blockers.

## Ownership of lowering areas

- `driver.patch` and `lower_checked.blood`: compiler admission, closed bundle, source locations, Rust function assembly, and the block loop. Keep new lowering out of the hook.
- `lower_inventory.blood`: whole-close coverage using the real backend rules. Changes to emission should keep audit and fragment eligibility in sync.
- `lower_app.blood`: whole-function module assembly and Rust source publication shared by program and fragment emission. Cross-module calls still resolve by unique closed row; sharding does not change the ABI or dependency closure.
- Extension files: `lower_types` / layout, `lower_scalar_ops`, `lower_places` / ownership, `lower_text` / buffers, `lower_calls` / failures, `lower_host`, and `lower_ffi`. The initial scalar rules are in `lower_checked`; move each area out as it grows. Keep platform/ABI `unsafe` out of generated bodies, in a reviewed adapter or runtime crate.

## Initial rules and limits

The initial domain is non-owning scalar/unit values, plain local places, control flow, and direct closed calls with scalar arguments/results. A Rust `Option` local represents a BIR register or slot across the basic-block dispatch; no default value is fabricated for an uninitialized slot. Rust function identifiers come from the closed unit row and a sanitized compiler label; comments retain the original labels and source positions. Direct callees are followed through resolved refs; implicit native runtime units are not lowered merely because the original backend linked them. No view clones are emitted. Both generated code and the build prohibit `unsafe`.

This is not an implementation of all closed BIR. It refuses unimplemented types, bound or inout places, effects, special entry ABIs, failure- or arena-bearing functions, and native link inputs. It does not yet provide runtime heap ownership, general borrowing and drop order, C/ObjC ABI, threading, or uncaught failure behavior. Checked operation tests must compare native diagnostics as well as status, not only that both programs stop. The source positions available here are the compiler's `UnitSource` line/column entries; synthetic locations are reported as such.
