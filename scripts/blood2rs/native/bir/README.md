# Checked BIR to Rust

This route patches a **copy** of the pinned Blood 0.0.28 compiler. It runs Blood's normal checking, instance selection and link closure, and substitutes a Rust writer at the bankless `--emit-ir` boundary. Plain invocations retain the native emission path. The generated executable does not call back into Blood. Unsupported operations fail with source locations rather than being replaced by stubs. This route does not use the Surface/facts or Python converters.

## Run the public command

See [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). Prepare the patched compiler, matching sealed std store and runtime in scratch:

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy"
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
```

Append `--reuse /absolute/blood-bir` to bundle an already built compiler from the same BIR revision. The store is specific to that executable image; a matching public version string is not enough. The wrappers acquire scheduler slots per build. Do not also wrap a whole suite or conversion in a slot.

The low-level command is `convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY`. Run it in a private workspace with pinned local std or a matching store in `BLOOD_STD_STORE`. It writes `main.rs` and its modules and builds `program` with rustc, using the checked native linker and macOS deployment target and SDK when present. It does not exercise the public driver or Cargo export.

## Probes

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/probes" 'my_area_*'
./tests_front.sh /absolute/blood2rs "$(command -v blood)" "$SCRATCH/compiler" "$SCRATCH/front"
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
```

`tests.sh` discovers `tests/NAME.blood`; pass names or quoted globs, or omit the filter to run all standalone fixtures. It compares exit status and both streams with native Blood and keeps a log per fixture. A `.refused` sidecar records an expected BIR refusal; remove it after the converted executable matches the native program. A `.native-refused` sidecar records required native diagnostics. A `.package` sidecar replaces the default manifest; `.check.sh` runs after a successful native/Rust comparison. Fixtures in subdirectories have separate runners. Set `BLOOD_BIR_TEST_JOBS=2` for two jobs with private caches and temporary directories. `tests_mixed.sh` separately checks the combined aggregate, projected `inout`, text and owned-buffer path; it does not treat a refusal as a pass.

`tests_front.sh` checks the public command, Cargo and a relocated Cargo rebuild with C/Objective-C and a static archive, refusal controls and deployment metadata. For a local-std probe, point `BIR_BUNDLE` at the published compiler directory, set `BLOOD2RS_BIR_RT` to the matching runtime and append `--local-std PINNED_STD_SOURCE`. This changes only the private test workspace.

`corpus.sh` accepts optional package directory names and returns nonzero on any refusal, build failure or oracle mismatch. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` to use the public command; it needs the compiler's sealed store (`std-store` in its bundle, or `BLOOD2RS_STD_STORE`). It uses the executable from `cargo-build.jsonl` rather than guessing the Cargo target path and does not edit the fixtures. Set `BLOOD_BIR_CORPUS_JOBS=2` for two independent packages at a time.

## Whole-close coverage and profiling

```sh
./inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
./profile-fragment.sh "$SCRATCH/coverage" "$SCRATCH/profile" 0:16 0:64
```

`coverage.json` counts every closed function, including implicit std/runtime units. `local_ready` considers each body alone. `linked_ready` excludes callers that transitively depend on refused bodies. Each blocker includes its affected-unit count, a count with no other blocker, a source example, and an isolated example when available. `entry_body_blockers` reports direct refusals. `entry_dependency_blocker` and `native_root_blocker` report paths from the entry and a separately selected native root, respectively. `entry_wrapper_refusal` can keep an otherwise dependency-closed entry from running without excluding its body from the library.

Omit `fragment` for a survey without Rust emission. With `fragment`, the same close writes the dependency-closed Rust subset. The wrapper verifies that the Rust root declares exactly the emitted shards and that distinct function rows match `linked_ready`. It compiles a library, never a partial executable. After rustc succeeds, `fragment-metrics.json` records functions, modules, Rust source bytes and library bytes. `profile-fragment.sh` reuses the exact emitted files and runtime archive; each `OPT_LEVEL:CGUS` pair records wall/user/system time, peak RSS in bytes and archive size. Keep the toolchain and scheduler fixed for comparisons. Fragment builds do not check native application linking, startup or behavior.

`layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` checks size and alignment witnesses, not behavior or C ABI. `test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` audits normally selected tests without executing them, reports linked-ready bodies and dispatch roots separately, and saves per-dispatch coverage in `cases/`. Set `BLOOD_BIR_NATIVE_TEST_SELECTION` to an official `blood --json test` receipt for those targets with `BLOOD_TEST_COHORT=0`, `BLOOD_NO_VERDICT_CACHE=1` and `BLOOD_DEV_BACKEND=llvm` to require identical test IDs, names and paths and a passing native execution. A matching audit does not prove the Rust test entry ABI or test behavior. Run all analysis in private workspaces; coordinate whole-application surveys with the audit worker.

## Lowering seams

`bir` owns the shared frame and survey wiring in `lower_checked.blood` and `lower_inventory.blood`. An area handler returns true only for an emitted operation or a checked no-op. Otherwise the dispatcher tries the next area or refuses. Solved ownership rows take precedence when they replace a legacy opcode.

| Area | Dispatch hook | Files and responsibility |
|---|---|---|
| `birdrop` | `rust_bir_ownership_inst` | `lower_ownership`, `lower_drop_glue`: checked rows, presence, take/drop and cleanup |
| `birplaces` | `rust_bir_places_inst` | `lower_places`, `lower_place_layout`: addresses, projections, views and inout |
| `birseq` | `rust_bir_sequences_inst` | `lower_text`, `lower_buffers` and sequence helpers: text, buffers and slices |
| `bircalls` | `rust_bir_calls_inst` | `lower_calls`, `lower_entry`, `lower_traps`: calls, service providers, entry and traps |
| `birfail` | `rust_bir_failure_inst` | `lower_failure_dispatch` and helpers: failure and closure ABI, function values, unwind and deadlines |
| `birval` | `rust_bir_values_inst` | `lower_values`, `lower_aggregates`, scalar and baked data lowering |
| `birffi` | `rust_bir_ffi_inst` | `lower_ffi` and C ABI helpers: calls, exports, callbacks, native objects and linker inputs |
| `birhost` | `rust_bir_host_inst` and checked host controller | `lower_host` and helpers: atomics, runtime state, TLS, processes and threads |

`birapp` coordinates application coverage and source modules, `bircheck` coordinates corpus and std tests, `birspeed` measures Rust build cost and `birfront` maintains the public wrapper. Keep native declarations, layout definitions and baked constants shared at crate scope. Cross-module calls resolve by unique closed row.

## Physical representation and boundaries

- Translate solved BIR, not Rust lifetimes. Values are `Copy` representations using the compiler's size, alignment and offsets, including reordered fields, tags and niches. Copying bits is not a retain. Only the checked ownership plan authorizes a semantic take, retain or drop; Rust `Drop` does not implement Blood cleanup. The layout bridge interns checked types and registers linked failure layouts. Keep local instruction identities and source origins, and use the ABI memo for the actual target and module.
- `rt::Slot<T>` starts uninitialized, and `rt::P<T>` transports a checked raw address for projections, references and inout. Do not fabricate initialized values or Rust references. Share the real slice/sequence/function headers. Generated frames use the state-machine shell except for verified single-block return or trap bodies. Comments retain compiler labels and checked source origins. There are no generated view clones.
- Native POSIX entry is the default; `BLOOD_B2R_STRICT_ENTRY=0` selects the legacy entry path for comparison. The checked startup plan passes real C `argc`/`argv` words to the safe Rust handler, initializes native state, and resolves the actual arena teardown and buffer flush dependencies. Success flushes libc streams, releases the program arena when used, then calls the linked buffer flush. Uncaught failure retains the separate `_exit(1)` path. A fragment installs neither the `rt::native_program_entry!` adapter nor process state.
- A checked runtime C marker resolves to its linked Blood helper. Direct-call staging prepares the native homes in order. A `ViewStrAsStr` argument lends bytes in a borrowed header live through the call. Managed stages require the actual instruction position and use the same checked after-instruction lifecycle as the emitter; do not admit a stage the renderer refused.
- Use the checked C ABI plan at foreign boundaries. A C counted slice lends the original pointer and checked `size_t` length; `@ptr` omits the length. Checked cases validate foreign tags before typed loads, marshal C integer widths and stage out-parameters before writeback. Unpadded scalar records can use a separate typed C mirror with generated layout checks; byte-storage layout alone does not prove the parameter ABI. Unsupported writable regions, union or padding freeze, non-null checks for unsupported aggregate cases, and other callback/Objective-C shapes remain refusals.
- Source-located traps use the compiler blame identity through `rust_bir_site_word` and `rt::process::{Site, LocatedSite}`. Compare exact native diagnostics as well as exit status. Keep all `unsafe` in `rt` with a `// SAFETY:` comment naming the relied-on compiler guarantee. The result is as safe as Blood machine code and its FFI contracts, not a general-purpose safe Rust pointer API.

Neither a passing refusal suite nor a compiled fragment proves application acceptance. Run the public command on an unmodified workspace and compare the linked executable with the native reference before claiming parity.
