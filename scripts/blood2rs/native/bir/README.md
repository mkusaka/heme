# Checked BIR to Rust

This route patches a **copy** of the pinned Blood 0.0.28 compiler. It uses Blood's normal checking, instance selection and link closure, and replaces the bankless `--emit-ir` writer with a Rust writer. The generated executable does not call back into Blood. Unsupported bodies are refused with a source location, not filled with stubs. Plain invocations of the patched compiler still use the upstream writer.

## Run the public command

See [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). Prepare a private compiler, matching sealed std store, and runtime bundle with:

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy" # on the shared Mac
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
```

Append `--reuse /absolute/blood-bir` to package a compiler already built from that BIR revision. The sealed std store must match the actual compiler image, not just its public version. With `BLOOD_BIR_HEAVY` set, the wrappers schedule individual build steps; do not wrap an entire conversion or suite in another slot.

The low-level development command is `convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY`, run from a private Blood workspace with pinned local std or a compatible `BLOOD_STD_STORE`. It compiles the emitted `main.rs` and its modules with `rustc` and publishes `program` only on success. This path does not exercise the public Blood driver or Cargo export. When the compiler records the macOS SDK and deployment target, the wrapper uses them for compilation and linking.

## Probes and coverage

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/probes" 'my_area_*'
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
./tests_front.sh /absolute/blood2rs "$(command -v blood)" "$SCRATCH/compiler" "$SCRATCH/front"
```

`tests.sh` discovers `tests/NAME.blood`; omit the trailing names or globs to run all standalone fixtures. A successful pair matches status and both native streams. A `.refused` sidecar records the current checked BIR refusal; remove it when verified behavior matches. A `.native-refused` sidecar records rejection by Blood itself; `.package` replaces the default manifest; `.check.sh` adds checks after a successful pair. Multi-file fixtures have their own runners. `BLOOD_BIR_TEST_JOBS=2` runs two isolated fixtures at once, with per-step scheduling. The standalone, corpus, and stress runners default package and object caches to per-case scratch directories. Supply only private explicit overrides.

Standalone and stress probes set `BLOOD_BACKTRACE=0` for deterministic trap comparisons. A matched trap under that setting verifies the exit status and diagnostic, not the default traceback. For example, the checked bounds trap on the `b88f4391` trial matches the native header, but without that setting the official native binary also emits stack frames while the generated binary emits only the header.

`corpus.sh` compares status, streams, and files against the checked-in native oracle. It retains per-case logs and exits nonzero on any refusal, build failure or mismatch. Optional trailing package names select a subset. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` to use the public command from a clean directory. That mode requires the exact compiler's sealed store (bundled, or set `BLOOD2RS_STD_STORE`) and reads the frontend's verified `cargo-build.jsonl` to find the actual executable, including explicit target directories. Set `BLOOD_BIR_CORPUS_JOBS=2` with the scheduler enabled to try two independent packages at a time. The public frontend suite additionally checks a relocated Cargo rebuild, native C/Objective-C and archive linking, and diagnostic controls. For a private local std probe without another sealed store, give `tests_front.sh` a published compiler directory, set `BLOOD2RS_BIR_RT` to its matching runtime, and append `--local-std PINNED_STD_SOURCE`.

`tests_mixed.sh` takes the same arguments as `tests.sh` and requires the combined route (aggregate layout, projected inout, text views, and owned buffer growth and cleanup). It is not an expected-refusal test.

`tests_std_stress.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...` discovers `tests/std_stress/*.blood` with required native `.exit` statuses and optional `.package` manifests for per-fixture capabilities. It uses default startup and compares exit status, both streams, and files created in separate clean working directories. It runs serially, bounds child runs with `timeout` or `gtimeout`, retains diagnostics and observations, and never counts timeouts, converter refusals, or build failures as passes.

`inventory.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY [fragment]` distinguishes `local_ready` bodies, dependency-closed `linked_ready` bodies, and `entry_linked_ready`. Each blocker reports affected units, units with only that blocker, and source examples. `entry_body_blockers` records local entry gaps; `entry_wrapper_refusal` records a wrapper refusal without excluding an otherwise ready body from the fragment. `entry_dependency_blocker` and `native_root_blocker` trace entry and native-root dependency gaps when a path is available. `fragment` emits and compiles only the dependency-closed subset as a Rust library, never a partial application. Coordinate whole-application inventory with the audit worker. `layouts.sh` checks compiler size/alignment witnesses, not behavior or foreign call ABI.

To measure rustc without another close, run `profile-fragment.sh EXISTING_FRAGMENT_DIR NEW_SCRATCH 0:16 0:64`. Each `OPT_LEVEL:CGUS` recompiles the same generated sources against the existing runtime, verifies input hashes, and records wall/user/system time, peak RSS, and archive size. Use the same toolchain and scheduler. Fragment timing does not measure executable linking or runtime behavior.

`test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` uses Blood's regular test selection to audit closed test bundles, but **does not execute any tests**. It reports linked-ready bodies and dispatch roots separately; per-dispatch coverage is saved in `cases/`. Each report must name the selected target and include at least one case with a content digest; duplicate selected IDs are refused. Set `BLOOD_BIR_NATIVE_TEST_SELECTION` to the official `blood --json test` receipt for the same targets with `BLOOD_TEST_COHORT=0`, `BLOOD_NO_VERDICT_CACHE=1`, and `BLOOD_DEV_BACKEND=llvm` to also require matching test IDs/names/paths, target, release/guard/sanitizer settings, selector scope, and per-case execution plans (including engine, deadline, and seed ranges), plus a fully executed passing native run. Passing the audit does not establish the test entry ABI or test behavior.

## Lowering seams and physical layout

`bir` owns cross-area frame and survey wiring. A dispatcher handler returns true only when it emits the operation or proves no machine work is required; otherwise the next area tries or the converter refuses. Solved ownership rows take precedence where they replace a legacy opcode.

| Owner | Main hook | Files and concerns |
|---|---|---|
| `birdrop` | `rust_bir_ownership_inst` | `lower_ownership`, `lower_drop_glue`: solved rows, take/drop, presence, cleanup |
| `birplaces` | `rust_bir_places_inst` and linked place dispatch | `lower_places`, `lower_place_layout`: projections, slots, views, inout |
| `birseq` | `rust_bir_sequences_inst` | `lower_text`, `lower_buffers` and sequence helpers: text, buffers, slices |
| `bircalls` | `rust_bir_calls_inst` | `lower_calls`, `lower_entry`, `lower_traps`: closed calls, entry and traps |
| `birfail` | `rust_bir_failure_inst` | `lower_failure_dispatch` and helpers: failure/closure ABI, function values, unwind |
| `birval` | `rust_bir_values_inst` | `lower_values`, `lower_aggregates`, scalar and baked data lowering |
| `birffi` | `rust_bir_ffi_inst` | `lower_ffi`, native link and export helpers: foreign calls, callbacks, host build inputs |
| `birhost` | checked host controller | `lower_host`, atomics, host state, TLS, process/thread operations |

`birapp` maintains coverage diagnostics and source module emission; `bircheck` maintains behavioral replay; `birfront` owns the public wrapper. `birspeed` measures and improves Rust compile time and generated size. Native declarations, layout definitions, and baked constants are shared at crate scope. Calls resolve to a unique closed row.

Translate solved BIR. Values use the compiler's physical `Copy` layout, including reordered fields, tags and niches. Copying bits is not a retain or clone. Only checked ownership authorizes semantic takes, retains and drops; do not infer Rust lifetimes or use Rust `Drop` for Blood values. The layout bridge interns checked frame/operation types and linked failure layouts. Preserve original instruction identity and source origins, and use the target-specific compiler ABI memo.

The shared `rt` crate provides `Slot<T>` for initially uninitialized storage and `P<T>` for typed address transport and checked projections, including unaligned layouts. Share checked sequence and function headers; leave cleanup to the ownership plan. `rust_bir_site_word` interns native diagnostic addresses using the compiler's source line or fallback expression identity. Raw operations stay in `rt`, with `// SAFETY:` naming the compiler guarantee. Generated Rust forbids `unsafe`. The runtime is as safe as Blood's machine-code and FFI contracts, not a general-purpose safe Rust pointer API.

## Startup, foreign boundaries and limits

On supported POSIX targets the program entry uses the native C `argc`/`argv` words and checked startup plan by default. `rt::native_program_entry!` installs a C entry only for an executable, not a fragment. Both emission and readiness include the checked wrapper's real arena, flush and failure-payload dependencies. On success the wrapper flushes libc streams, releases the program arena when selected, and calls the linked buffer flush. Uncaught failure retains its separate `_exit(1)` path. `BLOOD_B2R_STRICT_ENTRY=0` selects the legacy development mode; it does not authorize operations needing native startup. `tests_runtime_arguments.sh` checks real process argument selection. Checked C runtime markers follow the helper selected by the native registry.

Direct-call staging uses the native argument order and named homes for borrowed string headers. Managed stages require the actual counted instruction position and the matching after-instruction ownership rule. Checked terminal single-block frames emit directly; other frames use the dispatch loop. Repeated instructions share an origin note only within an uninterrupted run in one block; diagnostic locations are unchanged.

C ABI admission requires the native classification, not just an equal byte layout. Counted slices lend a pointer and checked `size_t` length; `@ptr` lends only the pointer. Writable records and slices validate foreign bool bytes and enum tags before typed loads and refuse unsupported union/padding freeze. Checked unpadded scalar records use separate typed C mirrors for by-value calls and exports, with size, alignment and field-offset checks. Tagged nullable record arguments and supported non-null read-only export pointers lend the original pointee. Target-width integers are narrowed to the checked C width; staged out-parameters validate before writeback. Checked C handles preserve the native null mapping and trap on a present zero handle, and checked export addresses bring their exact closed roots into the link. Other aggregate modes, lexical callbacks, and unsupported Objective-C call shapes still need their own checked lowering.

Refuse unsupported code and missing or contradictory facts with a source location. Neither a refusal-suite pass, a compiled fragment, nor an audit establishes application acceptance. Run the public command on the unmodified workspace and compare the linked executable with native Blood before claiming parity.
