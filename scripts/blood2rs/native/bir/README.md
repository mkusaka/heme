# Checked BIR Rust backend experiment

This is an independent route from the Surface/facts converter. It patches a **copy** of the pinned 0.0.28 compiler and runs the normal check, instance selection and link close. The hook at the bankless `--emit-ir` emission point substitutes a Rust writer, not a wrapper or a mixed Rust/LLVM executable. It never uses the Python converter or emits an unsupported operation as a stub. Plain invocations of the patched compiler retain the upstream emission path.

The public command is [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). The shell wrappers below are lower-level development probes, not part of that command. `build.sh` prepares the compiler, matching std store, and runtime bundle in one step.

Build the compiler once in scratch, or append `--reuse /path/to/blood-bir` to `build.sh` to package a compiler built from the same BIR revision with its matching std store and runtime. On the shared Mac set `BLOOD_BIR_HEAVY` for the wrappers to schedule individual build steps; do not wrap the entire suite in another slot.

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy"
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
# From a private copy of the input Blood workspace with local pinned std,
# or with BLOOD_STD_STORE pointing to a compatible sealed store:
/path/to/convert.sh \
  "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/rust"
```

The conversion command writes `main.rs` and compiles it with `rustc` into `program` if conversion succeeds. The executable contains no fallback to Blood; `main.rs` is the source that was compiled, not an edited or postprocessed copy. Use a fresh output directory. On the shared host, set `BLOOD_BIR_HEAVY=~/.cache/b2r/bin/heavy` for the wrappers so each compile step acquires its own slot. Do not also wrap the entire test or conversion command. To run the paired probes and refusal controls:

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/tests"
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
```

The probe runner discovers `tests/NAME.blood` and retains a log per fixture. Pass names or quoted globs such as `'trap_*'` after the output directory to run a subset. A sibling `NAME.package` replaces the default manifest. A `NAME.refused` sidecar records the current checked BIR refusal; remove it when verified native and Rust behavior match. A `NAME.native-refused` sidecar records a rejection by Blood itself. A `NAME.check.sh` can assert more than status and streams for a paired fixture. Native-source and other multi-file fixtures have separate runners. `BLOOD_BIR_TEST_JOBS=2` runs two independent fixtures at once, each with a private cache and temporary directory and the same per-step scheduler.

The corpus runner tries every package, retains per-package conversion/replay logs, and returns nonzero on any refusal, build failure or behavioral mismatch. Optional package directory names select a subset. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` to use the public command from a clean directory instead of `convert.sh`. This mode needs the sealed store paired with the compiler (`std-store` in its bundle or an explicit `BLOOD2RS_STD_STORE`) and does not edit the fixtures. For a Cargo-link differential and refusal controls, run `./tests_front.sh BLOOD2RS OFFICIAL_BLOOD BIR_BUNDLE NEW_SCRATCH`. Set `BLOOD_BIR_CORPUS_JOBS=2` with the scheduler enabled to try two independent packages at a time.

`tests_mixed.sh` takes the same arguments as `tests.sh` and requires the combined route: nested aggregate layout, projected inout, text views, and growth and cleanup of an owned buffer. It is an acceptance probe, not an expected-refusal test.

## Whole-close coverage

```sh
/path/to/inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
```

`coverage.json` counts every closed function, including implicit std/runtime units. Each blocker has a distinct-unit count, a count of units with only that blocker, and a source example. `only_example` comes from a unit with exactly one blocker and is absent or null when none exists. `entry_body_blockers` lists direct refusals in the entry's own body; an empty list does not establish that its callees are supported. `entry_wrapper_refusal` records a program-wrapper refusal for an otherwise dependency-closed entry body. That refusal clears `entry_linked_ready` but does not remove the body from the library fragment. `entry_dependency_blocker` traces a locally supported entry to one nearest refused dependency. `native_root_blocker` gives one nearest refusal reached from a separately selected native link root. Both include the path and a source example from its terminal body. `local_ready` considers each body alone; `linked_ready` also removes every transitive caller of a refused body. `fragment` writes the audit and the dependency-closed Rust modules from the same close, then compiles them as a Rust library, never as a partial executable. It does not imply that the entry or the original program's native link inputs are supported. The wrapper checks that distinct emitted function rows match `linked_ready` and writes `fragment-metrics.json` (functions, modules, Rust source bytes and library bytes) only after rustc succeeds. Omit `fragment` for the audit only. The wrapper uses `jq` to sort the raw report by isolated blockers.

To check only the physical type representations, run `layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` from the same workspace. It compiles generated size and alignment assertions with rustc. This does not check behavior, native link inputs, or the C ABI for aggregate parameters.

For closed test bundles, run `test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` from a private Blood workspace. For example, from the compiler copy, select `std/text/bytes_tests.blood`. This uses normal `blood test` selection, but **does not execute any tests**. It checks each audit against the original selection receipt and reports body and dispatch coverage separately. Passing the audit does not imply the test entry ABI or test behavior is implemented.

## Lowering seams

`bir` owns the cross-area dispatch in `lower_checked.blood`. Its instruction dispatcher calls each area once. An area returns `true` only for an operation it emitted or proved needs no machine work; `false` lets another area try. An owned but unsupported operation fails with its opcode and source location. Solved ownership goes first because the native emitter uses an ownership row in place of the legacy opcode. Keep `unsafe` in the shared `rt` crate; generated Rust forbids it.

| Owner | Dispatch hook | Files and responsibility |
|---|---|---|
| `birdrop` | `rust_bir_ownership_inst` | `lower_ownership`, `lower_drop_glue`: ownership rows, slot take/drop, and counted cleanup |
| `birplaces` | `rust_bir_places_inst` | `lower_places`, `lower_place_layout`: address projection, frame slots, loans, inout and views |
| `birseq` | `rust_bir_sequences_inst` | `lower_text`, `lower_buffers`: text, slice and buffer operations |
| `bircalls` | `rust_bir_calls_inst` | `lower_calls`, `lower_traps`, `lower_entry`: closed calls, service providers, entry and traps |
| `birfail` | `rust_bir_failure_inst`, `rust_bir_failure_gap` | `lower_failure_dispatch`, failure-specific helpers: checked failure/closure ABI, function values, unwinding and deadlines |
| `birval` | `rust_bir_values_inst`, `rust_bir_value_gap` | `lower_values`, `lower_scalar_ops`, `lower_aggregates`, `lower_baked_data`: value operations, lanes, casts/math, constants and budgets; coordinate physical layout changes with the integrator |
| `birffi` | `rust_bir_ffi_inst`, `rust_bir_ffi_gap` | `lower_ffi`, `lower_ffi_slices`, and C export helpers: C ABI, callbacks, Objective-C, original host builds and linker inputs |
| `birhost` | `rust_bir_host_inst` | `lower_host`, `lower_atomics`: host/runtime ops, atomics, processes, threads, TLS and target operations |

`birapp` maintains coverage diagnostics and source modules (`lower_inventory` and `lower_app`); `bircheck` owns paired corpus and std tests; `birfront` owns the one-command wrapper. Keep native declarations, layout definitions, and baked constants shared at crate scope. Cross-module calls resolve by unique closed row.

## Shared physical representation contract

Translate solved BIR; do not infer Rust lifetimes. Every runtime value is `Copy` and has the compiler's target size, alignment and byte layout. A Rust bit copy is not a Blood clone or retain. Only the BIR ownership plan may cause a semantic take, retain or drop. Use compiler layout queries for offsets, including reordered fields, packed variants, and niches. Never use a guessed Rust field offset or Rust enum ABI. Internal Rust calling conventions are independent of the C ABI; use the compiler's actual C plan at external boundaries (equal byte layout alone does not prove equal by-value calling conventions).

- Layout bridge (`blood.link`): `RustLayoutBuilder.new(nominals)`, `.register_failure(link_unit, function)` for all closed callees before interning any caller, `.unit(link_unit, function)`, `.constant(const_slice)`, then `.finish()`. The bridge uses the native type interner and failure-result registration. It indexes frame types and the BIR schema's type operands, not unused local type-pool entries. The result has a global `BirModule` and row-to-`LayoutId` map; `RustUnitTypes.types` maps a used local BIR type id to that module's type id. Preserve local instruction IDs and source origins. Use a target `compiler.AbiMemo` with this module, not one memo across different modules.
- Runtime boundary (`native/bir/rt`): agree on `rt::P<T>` for thin typed raw addresses and `rt::Slot<T>` for addressed frame storage. `P` exposes construction from a live slot, typed byte projection, load/store, and explicit `expose_address`/`from_address` address-word conversion. Field access must support unaligned checked layouts. `Slot` starts uninitialized; taking clears the logical slot rather than inventing a zero value. Share the runtime header types for slice/pair-view (`ptr`, `len`), `str`/`buf` (`ptr`, `len`, `cap`), and function/closure (`code`, `env`). Ownership and loan proofs belong to the checked program, not to Rust references or Rust `Drop`.
- Program entry uses C `argc` and `argv` words before the first checked call. The POSIX entry adapter is `rt::native_program_entry!(handler)` in an executable crate with `#![no_main]`; the safe handler takes `(u64, u64)` and returns `i32`. The adapter must not be emitted for a fragment. If selected by the link, `std.rt.buf_flush` is an entry dependency in both code generation and the readiness graph.
- Runtime calls taking a native diagnostic address use `rust_bir_site_word`, which interns compiler blame identities with the source line or fallback expression. Its `rt::process::{Site, LocatedSite}` statics contain relative offsets to NUL-terminated diagnostic text; pass the exposed word, not a Rust string address.
- The runtime API is internal to generated checked programs. It is as safe as the Blood backend and its compiler/FFI contracts, not a safe general-purpose Rust pointer API. Put all raw operations in the runtime crate, each with its compiler guarantee stated in a `// SAFETY:` comment. Generated Rust contains no `unsafe` operations. Refuse missing or contradictory layout/ownership facts and any operation without a rule. Mode `fragment` deliberately measures a library subset; it is not complete-program conversion.

## Current rules and limits

The lowering includes scalar values, non-owning inline tuples, structs and enums, linked constants, physical place projections, control flow, and direct closed calls. Generated frames store `Copy` values in `rt::Slot<T>`, whose storage starts uninitialized; BIR controls when a place can be read or overwritten. A verified function consisting only of block 0 with a return or trap emits that block directly. Other functions retain the state-machine shell. `rt::P<T>` is a typed raw address for inout parameters, places, and thin references. The runtime exposes `ptr`, `read`, `write`, `project`, and raw-pointer transport for compiler-verified uses. No view clones are emitted. Generated Rust prohibits `unsafe`; the separate `rt` crate implements Blood's machine semantics, not a sound, idiomatic safe Rust API. Rust function identifiers come from the closed unit row and a sanitized compiler label; comments retain the original labels and source positions. Direct callees are followed through resolved refs; implicit native runtime units are not lowered merely because the original backend linked them.

This is not an implementation of all closed BIR. It refuses operations requiring unsupported layouts or effects, including recursive cell access, heap-backed ownership and cleanup, failure routing, and special entry conventions. C slice arguments lend the original data pointer and, for the counted form, its checked length as `size_t`. The `@ptr` form does not pass a count. Writable slice element layouts that may need foreign tag checks or union freeze are explicitly refused. Equal physical layouts do not establish general C aggregate or Objective-C call support. Checked operation tests must compare native diagnostics as well as status, not only that both programs stop. The source positions available here are the compiler's `UnitSource` line/column entries; synthetic locations are reported as such.
