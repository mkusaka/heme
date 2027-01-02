# Checked BIR to Rust

This route patches a **copy** of the pinned Blood 0.0.28 compiler. Native checking, instance selection and link closure run first; the Rust writer replaces native emission at the bankless `--emit-ir` boundary. Ordinary compiler invocations retain the native writer. The generated executable does not call back into Blood. This route does not use the Surface/facts readers or Python converters.

## Run the public command

Prepare the patched compiler, its matching sealed std store and runtime in private scratch:

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy"
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
```

Append `--reuse /absolute/blood-bir` to bundle a compiler built from the same BIR revision. The sealed store must match the executable, not just its version string. Then use [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). Use private caches and temporary directories. With `BLOOD_BIR_HEAVY` set, the wrappers schedule individual build steps; do not put another scheduler slot around a conversion or test suite.

For development, `convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` runs from a private workspace with pinned local std or a matching `BLOOD_STD_STORE`. It emits `main.rs` and its modules, invokes rustc with the checked native linker arguments (including the macOS SDK and deployment target when present), and publishes `program` only on success. It does not exercise the public driver or Cargo. Native executable export requires the closed target to match the compiler host. Cross-target audit or fragment success does not prove native linking or execution.

The exported Cargo workspace defaults to a cold dev build without Rust DWARF or incremental state. Dev and release use 64 codegen units and Cargo's usual optimization and checked-arithmetic defaults. For Rust debug information, use `CARGO_PROFILE_DEV_DEBUG=2`. For an optimized Rust build, run `cargo build --offline --release` in the exported workspace. These Cargo settings do not change the checked Blood source locations.

## Differential probes

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/probes" 'my_area_*'
./tests_front.sh /absolute/blood2rs "$(command -v blood)" "$SCRATCH/compiler" "$SCRATCH/front"
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
```

- `tests.sh` discovers `tests/NAME.blood`; pass names or quoted globs, or omit filters to run all standalone fixtures. It compares native exit status and both streams. Use `.refused` for a checked BIR refusal and `.native-refused` for required native rejection. `.package` replaces the default manifest; `.check.sh` adds checks after a successful comparison. Multi-file fixtures have dedicated runners. `BLOOD_BIR_TEST_JOBS=2` runs two isolated jobs.
- `tests_front.sh` checks the public command, a Cargo build and a relocated Cargo rebuild with C/Objective-C and a static archive, refusal controls, and deployment metadata. To test a published compiler without a new std store, use its directory as `BIR_BUNDLE`, set `BLOOD2RS_BIR_RT` to the matching runtime and append `--local-std PINNED_STD_SOURCE`.
- `corpus.sh` compares status, streams and files against the checked-in native oracle. It accepts optional package names. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` to use the public command with the matching sealed store, bundled or set by `BLOOD2RS_STD_STORE`. It locates the executable through `cargo-build.jsonl`. `BLOOD_BIR_CORPUS_JOBS=2` schedules two independent packages.
- `tests_mixed.sh` exercises aggregate layout, projected `inout`, text views and owned-buffer growth together. `tests_runtime_arguments.sh` checks real process arguments with native startup. `tests_std_stress.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...` uses the fixtures in `tests/std_stress/` with required `.exit` statuses and optional `.package` manifests. It compares both streams and created file nodes, matching symlink targets without following them. `bash tests_probe_files.sh` tests that comparator without a compiler.

The standalone, corpus and stress runners default to per-case private package and object caches. Override these only with private paths. A refusal, build failure or timeout never counts as matching behavior. Quiet trap probes use `BLOOD_BACKTRACE=0` to compare status and the primary source-located diagnostic. The Rust runtime does not reproduce native stack frames or process-wide crash signal diagnostics.

### Original test execution

Set `BLOOD_B2R_TEST_BUILD=/absolute/path/to/build-test-report.sh` and run the patched compiler's normal `test` command in a private workspace. The builder and runtime must match that compiler. Set `BLOOD_TEST_COHORT=1` to share a checked Rust build among compatible cases. Children receive their checked test IDs and run up to eight at a time under the existing test jobserver. `BLOOD_B2R_REPORT_SHARED_ONLY=1` renders a compatible group once before publication. A lowering refusal can trigger a source-located survey and re-close of supported cases; a link or builder refusal keeps its diagnostic and does not retry the shared build as singletons. Without that setting a failed cohort can fall back to Rust singletons, never to execution of native Blood. The Report route does not reuse native verdicts.

The Report dispatcher supports plain POSIX native cases, not seed, tape, fiber or source-update modes. Named failures use checked tags and the native termination protocol, including for owning payloads. Lowered Skip checks write the native exclusive marker; if the marker cannot be committed, the original assertion path remains. `tests_report.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH` checks matching receipts, cohort dispatch and fallback, and refusal even when native verdicts are available.

Compare retained reports with:

```sh
jq -se --argjson scope '["src/example_tests.blood"]' \
  -f compare-original-tests.jq NATIVE_JSON RUST_JSON
```

The comparator checks file scope, test identity, fresh observations and matching execution plans, with cone metadata reported separately. Pass `--argjson expected_ids '["7:1","7:2"]'` using an independent selection manifest to catch omissions from both receipts. The default deadline is 30 seconds; `--argjson deadline_ms MILLISECONDS` selects another fixed deadline. It does not run tests or inspect executables. `bash tests_original_comparison.sh` checks the comparator without building the compiler.

## Coverage and profiling

```sh
./inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
./profile-fragment.sh "$SCRATCH/coverage" "$SCRATCH/profile" 0:16 0:64
```

`coverage.json` counts all closed functions, including implicit std and runtime units. `local_ready` counts bodies admissible in isolation; `linked_ready` excludes transitive callers of refused bodies. Blockers report affected units, units with that blocker alone, and source examples. `entry_body_blockers` lists issues in the entry body; `entry_dependency_blocker` and `native_root_blocker` trace dependency gaps. `entry_wrapper_refusal` can clear `entry_linked_ready` without excluding an otherwise ready body from a library fragment.

Omit `fragment` for audit only. With `fragment`, the wrapper checks that the Rust root declares exactly the emitted shards and that distinct body rows match `linked_ready`, then compiles a library, not a partial executable. After rustc succeeds, `fragment-metrics.json` records functions, modules, source bytes and archive bytes. `profile-fragment.sh` reuses the emitted sources and runtime archive; each `OPT_LEVEL:CGUS` pair measures wall/user/system time, peak RSS and archive bytes. Use the same Rust toolchain and scheduler for comparisons. Fragment profiling does not measure executable linking or runtime.

`layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` checks compiler size and alignment witnesses, not behavior or C ABI. `test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` audits normal test selection **without execution**, distinguishing body and dispatch-root readiness in `cases/`. It rejects duplicate IDs and missing case content digests. Set `BLOOD_BIR_NATIVE_TEST_SELECTION` to the fully executed, passing `blood --json test` receipt for the same targets, run with `BLOOD_TEST_COHORT=0`, `BLOOD_NO_VERDICT_CACHE=1` and `BLOOD_DEV_BACKEND=llvm`. The audit then also verifies target, run settings, selector scope, exact cases and per-case execution plans. This is not evidence of the converted Report ABI or behavior. Use private workspaces and coordinate whole-application surveys with the audit worker.

## Lowering boundaries

The shared entry points are `lower_checked.blood` and `lower_inventory.blood`. A handler claims an instruction only after emitting it or proving it has no machine work. Solved ownership takes precedence over the legacy opcode. A survey refusal cannot authorize later cleanup or publication.

| Owner | Lowering area |
|---|---|
| `bir` | Shared checked frame and survey wiring |
| `birdrop` | `lower_ownership`, `lower_drop_glue`: presence, take, retain and cleanup |
| `birplaces` | `lower_places`, `lower_place_layout`: addresses, projections, views and `inout` |
| `birseq` | `lower_text`, `lower_buffers` and sequence helpers |
| `bircalls` | `lower_calls`, `lower_entry`, `lower_traps`: resolved calls, native entry and traps |
| `birfail` | `lower_failure_dispatch` and helpers: failures, callable ABI and unwind |
| `birval` | `lower_values`, `lower_aggregates`: scalar, aggregate and baked values |
| `birffi` | `lower_ffi` and C ABI helpers: calls, exports, callbacks and native link inputs |
| `birhost` | `lower_host` and helpers: atomics, process state, threads and TLS |

`birapp` coordinates application closure and emission, `bircheck` coordinates corpus and original-test comparisons, `birspeed` measures build cost and `birfront` owns the public driver.

- **Layout and ownership.** The native type interner registers linked failure layouts before caller frames. Use `compiler.AbiMemo` for the actual target and module. Physical values are `Copy` representations, including reordered fields, tags and niches; copying bits is not retaining. `S` names `rt::Slot<T>`, whose `EMPTY` binding creates distinct uninitialized storage. An undefined trivial register needs no storage, but its type is still checked. Managed homes follow checked presence rules. `rt::P<T>` carries typed addresses and supports checked unaligned projections; never invent initialized values or Rust references. Blood cleanup follows the checked plan, not Rust `Drop`.
- **Recursive values and arena storage.** Native Program-mode drop worklists copy their disposal payload before release; retain worklists refer to fresh live destination slots. COW retains only elements copied to the detached buffer. An owned arena fill retains each copied element, registers per-element drop for a nonempty slice, and permits checked dead-use cleanup of the original initializer without moving it. `Fork.Seal` only authorizes its owning result after successful checked lowering of the exact destination, raw task and ticket; it does not consume the raw task.
- **Baked storage.** A verified staging group may read an inline projection by value from the original checked constant image; the whole-root extent, bounds and steps stay checked at their original positions. Groups needing an address, writable home or owning materialization use the ordinary copy and place rules. A cached source image does not authorize a borrowed projection of sequence-backed cells.
- **Frames and calls.** Calls resolve a unique closed row. Declarations, layouts and baked data are shared at crate scope. Terminal blocks emit directly; proved small acyclic frames and single-loop quotients can use labeled blocks. A bounded natural loop in a larger frame can share one dispatch arm when only the header admits entry and removing header backedges leaves an acyclic body. A jump chain can share an arm only when each contracted target has one incoming edge and is not the entry. Original instruction positions still govern cleanup, traps and budgets. Names retain sanitized compiler labels; comments retain original labels and checked source positions. Borrowed `ViewStrAsStr` headers are staged in argument order before ordinary operands. Indirect managed moves require exact type identity and a checked unique nonborrowed last use, or a uniquely defined `StrConst` proved static by the pinned ownership rule. A runtime-retained indirect home remains unsupported. Semantically necessary view clones must be counted.
- **Scalar storage and budgets.** A trivial scalar with one definition can be a Rust `let` when all uses are scalar expressions or terminators in its checked block. Cross-block, address and ownership uses keep slots, as do operands discovered only in native `TestCheck` diagnostics. Allocation-budget frames narrow the inherited deadline against the same consumption counter and restore it before final slot cleanup.
- **Startup and host profile.** Native POSIX entry is default. The adapter passes real C `argc` and `argv`; both emission and readiness include its actual teardown, flush and failure-payload edges. Success flushes libc, releases any selected program arena, then calls the linked buffer flush. Uncaught failure uses the separate `_exit(1)` path. A fragment installs no entry or process state. `BLOOD_B2R_STRICT_ENTRY=0` selects legacy entry and cannot authorize native startup operations. The host baseline ISA derives from the same C flags as native LLVM. `CpuHas` intersects allowed target features with runtime detection; this is not per-function override support or direct-backend parity.
- **Foreign ABI.** Equal storage layouts do not prove calling conventions. Counted slices lend the original pointer and checked `size_t` length; `@ptr` omits the length. Supported paths validate foreign bool and enum tags, marshal target-width C integers and stage outputs before writeback. Checked unpadded scalar records use separate typed C mirrors with size, alignment and offset checks. Checked handle and symbol-address rules preserve nullability and closed export edges. Host C and Objective-C objects use their original native link inputs. Unsupported union or padding freeze, other aggregate modes, lexical captures crossing C, and unsupported Objective-C shapes remain explicit refusals.
- **Native export visibility.** The macOS program link receipt hides emitted internal runtime hooks without removing their in-image C linkage. The native visibility classifier excludes signal-safe callbacks from public roots, but signal-safe C export wrappers still refuse before emission. An explicit Blood `--dev` request also keeps successfully emitted public C exports, including exports reached only by a direct Blood call. The default Blood Release request permits dead stripping regardless of Cargo's profile. Active OS-restricted exports require macOS program link mode. Direct Blood calls to excluded exports keep the native-pruned internal traps without publishing a C name, with empty pruned instruction and cleanup rows and no closed native root for the export.
- **Safety and diagnostics.** Raw operations belong in the runtime and FFI adapter, with `// SAFETY:` comments documenting their compiler guarantees. Generated Rust forbids `unsafe`. The runtime is internal to checked programs, not a general-purpose safe pointer API. Source-located traps use the compiler's blame identity; native helpers requiring a diagnostic address receive the checked site word rather than a Rust string address.

Coverage is not universal. Refuse unsupported operations and missing or contradictory information with a concrete reason and a source location. Neither a passing refusal suite nor a compiled fragment proves application acceptance: use the public command on unchanged input and compare the actual executable with native Blood.
