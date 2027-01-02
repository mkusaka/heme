# Checked BIR to Rust

This route patches a **copy** of the pinned Blood 0.0.28 compiler. It uses Blood's normal checking, instance selection and link closure, and replaces the bankless `--emit-ir` writer with a Rust writer. The generated executable does not call back into Blood. The compiler refuses unsupported bodies with their source location; it does not fill them with stubs.

## Run the public command

See [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). To prepare a private compiler, sealed std store and runtime bundle in one step:

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy" # on the shared Mac
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
```

Append `--reuse /absolute/blood-bir` to bundle an already built compiler from the same revision. Its executable image must match the sealed store; matching public version strings are insufficient. On the shared host the wrappers acquire a scheduler slot for each build. Do not wrap a whole suite or conversion in another slot when `BLOOD_BIR_HEAVY` is set.

The low-level development command is `convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY`, run from a private Blood workspace with pinned local std or a compatible sealed store. It compiles the emitted crate with `rustc` and writes `program`. It does not exercise the public Blood driver or Cargo export.

## Probes and coverage

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/probes" 'my_area_*'
./tests_front.sh /absolute/blood2rs "$(command -v blood)" "$SCRATCH/compiler" "$SCRATCH/front"
```

`tests.sh` discovers `tests/NAME.blood`; omit the trailing glob to run all standalone fixtures. Expected behavior is the native exit status and both streams. Add a sibling `.refused` only when conversion is intentionally refused, and delete it when the lowering works. Optional siblings are `.native-refused`, `.package`, and `.check.sh`. Fixtures in directories use their own runners. `BLOOD_BIR_TEST_JOBS` controls the number of jobs (one by default); the scheduler still applies per build. The public-command fixture checks a Cargo build and a relocated Cargo rebuild with C/Objective-C and a static archive, plus refusal and metadata checks. To use a published compiler without making another sealed store just for a probe, point `BIR_BUNDLE` at its directory, set `BLOOD2RS_BIR_RT` to the matching runtime, and append `--local-std PINNED_STD_SOURCE`. Only the private test workspace is then configured with a local std member.

`corpus.sh BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [PACKAGE ...]` keeps per-case logs, compares against the checked-in corpus oracle and exits nonzero if any case fails. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` to run the public command from a clean directory. That mode needs the exact compiler's sealed store (bundled, or set `BLOOD2RS_STD_STORE`).

`inventory.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY [fragment]` is an analysis command, not part of conversion. `coverage.json` distinguishes locally admissible bodies, dependency-closed bodies, and entry admission. `fragment` writes and compiles a Rust library of the linked-ready subset, never a partial application. `layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` checks size and alignment witnesses, not behavior or C ABI. `test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` audits Blood's selected test bundles without executing them. Run these in private workspaces; coordinate any whole-application inventory with the audit worker.

## Lowering seams and safety

The integration lead merges the area branches. `bir` owns the shared frame and survey wiring in `lower_checked.blood` and `lower_inventory.blood`. Each area handler returns true only when it emits the opcode or proves that it needs no machine work; otherwise the dispatcher tries the next area or refuses. Solved ownership rows take precedence where they replace the legacy opcode.

| Area | Main hook | Files and concerns |
|---|---|---|
| Ownership | `rust_bir_ownership_inst` | `lower_ownership`, `lower_drop_glue`: solved rows, take/drop, presence and cleanup |
| Places | `rust_bir_places_inst` | `lower_places`, `lower_place_layout`: projections, addresses, views and inout |
| Sequences | `rust_bir_sequences_inst` | `lower_text`, `lower_buffers` and sequence modules: text, buffers and slices |
| Calls | `rust_bir_calls_inst` | `lower_calls`, `lower_entry`, `lower_traps`: closed calls, entries and traps |
| Failures | `rust_bir_failure_inst` | `lower_failure_dispatch` and helpers: failure and closure ABI, function values, unwind |
| Values | `rust_bir_values_inst` | `lower_values`, `lower_aggregates`, scalar and baked data lowering |
| FFI | `rust_bir_ffi_inst` | `lower_ffi`, native links and C export helpers: host language objects, C calling conventions and callbacks |
| Runtime | `rust_bir_host_inst` and checked host controller | `lower_host`, atomics, host state, TLS and process operations |

Translate solved BIR; do not infer Rust lifetimes or use Rust `Drop` for Blood values. Values are `Copy` and use the compiler's physical size, alignment and offsets, including reordered fields, tags and niches. Copying bits is not a retain or clone. Only the checked ownership plan authorizes a semantic take, retain or drop. Use the compiler's C ABI plan at foreign boundaries: matching field offsets alone does not prove the same argument convention.

- The compiler layout bridge interns checked frame types and operation type operands, and registers linked failure layouts. Preserve local instruction identity and source origins. Use the target-specific compiler ABI memo, not a guessed Rust layout.
- The shared `rt` crate provides `Slot<T>` for initially uninitialized storage and `P<T>` for typed address transport and checked projections. Never turn a raw checked view into an arbitrary Rust reference. Share compiler-layout sequence and function headers; leave cleanup to the checked plan.
- Entry admission and its synthetic dependencies are distinct from ordinary function admission. Where the native POSIX startup plan is active, the adapter consumes real C `argc`/`argv` and queues the same flush and cleanup dependencies. A fragment does not emit a program entry adapter.
- Keep every raw operation in `rt`, with a `// SAFETY:` comment naming the compiler guarantee. Generated Rust forbids `unsafe`. The result is as safe as the corresponding Blood machine code and its FFI contracts, not safe Rust in the idiomatic sense.

Neither a refusal-suite pass nor a compiled fragment proves application acceptance. Run the public command on an unmodified workspace, then compare the linked executable against the native reference before claiming parity.
