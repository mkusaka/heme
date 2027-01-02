# Checked BIR to Rust

This route patches a **copy** of the pinned Blood 0.0.28 compiler. It uses native checking, instance selection and link closure, then substitutes a Rust writer at the bankless `--emit-ir` boundary. Ordinary compiler invocations retain the native writer. The generated executable does not call back into Blood. This route does not use the Surface/facts readers or the Python converters.

## Run the public command

Prepare the patched compiler, its sealed std store and matching runtime in private scratch:

```sh
export BLOOD_BIR_HEAVY="$HOME/.cache/b2r/bin/heavy"
"$BLOOD_BIR_HEAVY" ./build.sh "$(command -v blood)" "$BLOOD_SRC" "$SCRATCH/compiler"
```

Append `--reuse /absolute/blood-bir` to bundle a compiler built from the same BIR revision. The sealed store must match the compiler executable, not just its version string. Then use [`blood2rs convert PROJECT --entry NAME --out DIR --build`](../README.md#convert-a-blood-project). Use private package and object caches and temporary directories. With `BLOOD_BIR_HEAVY` set, wrappers schedule individual build steps; do not wrap an entire suite or conversion in another slot.

For development, `convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` runs from a private workspace with pinned local std or a matching `BLOOD_STD_STORE`. It emits `main.rs` and its modules, invokes rustc with the checked native linker inputs and macOS deployment target and SDK when present, and publishes `program` only on success. It does not exercise the public driver or Cargo. Native executable export requires the closed target to match the compiler host. A foreign-target audit or fragment does not prove native linking or execution.

The Cargo export defaults to a cold dev build without Rust DWARF or incremental state. Dev and release use 64 codegen units and Cargo's normal optimization and checked-arithmetic defaults. Set `CARGO_PROFILE_DEV_DEBUG=2` when running Cargo if you need Rust debug information; Blood diagnostic sites and source notes are independent of this setting. For an optimized build, run `cargo build --offline --release` in the exported workspace.

## Differential probes

```sh
./tests.sh "$(command -v blood)" "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/probes" 'my_area_*'
./tests_front.sh /absolute/blood2rs "$(command -v blood)" "$SCRATCH/compiler" "$SCRATCH/front"
./corpus.sh "$SCRATCH/compiler/blood-bir" "$BLOOD_SRC/std" "$SCRATCH/corpus"
```

- `tests.sh` discovers `tests/NAME.blood`; pass names or quoted globs, or omit the filter to run all standalone fixtures. It compares exit status and both streams with native Blood. A `.refused` sidecar records an expected BIR refusal; remove it when the converted executable matches. A `.native-refused` sidecar records required native rejection. `.package` replaces the default manifest, and `.check.sh` runs after a successful comparison. Tests in subdirectories have their own runners. Set `BLOOD_BIR_TEST_JOBS=2` for two isolated jobs.
- `tests_front.sh` checks the public command, a Cargo build and a relocated Cargo rebuild with C/Objective-C and a static archive, refusal controls and deployment metadata. To test a published compiler with local std instead of making a new store, use its directory as `BIR_BUNDLE`, set `BLOOD2RS_BIR_RT` to the matching runtime, and append `--local-std PINNED_STD_SOURCE`.
- `corpus.sh` compares status, streams and files against the checked-in native oracle. It accepts optional package names. Set `BLOOD_BIR_FRONT=/absolute/blood2rs` for the public-command route with a matching sealed store (in the bundle or `BLOOD2RS_STD_STORE`). It reads the executable from `cargo-build.jsonl` rather than guessing its path. Set `BLOOD_BIR_CORPUS_JOBS=2` for two independent packages at a time.
- `tests_mixed.sh` checks aggregate layout, projected `inout`, text views and owned-buffer growth together. `tests_runtime_arguments.sh` checks real process arguments with native startup. `tests_std_stress.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...` runs std-heavy cases with default startup. It uses a required native `.exit` status and optional `.package` manifest for each source in `tests/std_stress/`. It compares both streams and created files, checking node types and symlink targets without following links. `bash tests_probe_files.sh` tests that comparator without a compiler. Neither refusal nor timeout counts as a successful differential.

To execute original tests as Rust, set `BLOOD_B2R_TEST_BUILD=/absolute/path/to/build-test-report.sh` and run the patched compiler's normal `test` command in a private workspace. The builder and runtime must match that compiler. The converted runner uses the native test protocol, but does not reuse native verdicts or fall back to running native Blood code. It supports plain POSIX native cases in the checked dispatcher; seed, tape, fiber and source-update modes are not supported. `tests_report.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH` verifies passing and named-failure receipts and refusal even when native verdicts are available. This is separate from application conversion and test inventory.

## Coverage and profiling

```sh
./inventory.sh "$SCRATCH/compiler/blood-bir" "$SCRATCH/input-db" package.main "$SCRATCH/coverage" fragment
./profile-fragment.sh "$SCRATCH/coverage" "$SCRATCH/profile" 0:16 0:64
```

`coverage.json` counts all closed functions, including implicit std/runtime units. `local_ready` counts admissible bodies in isolation; `linked_ready` excludes transitive callers of refused bodies. The wrapper sorts blockers with `jq` by isolated-unit count. Each blocker records affected-unit and isolated-blocker counts, with a source example and an isolated `only_example` when one exists. `entry_body_blockers` lists direct refusals in the entry. `entry_dependency_blocker` and `native_root_blocker` trace paths to refused dependencies. `entry_wrapper_refusal` can clear `entry_linked_ready` without excluding an otherwise ready entry body from a library fragment.

Omit `fragment` for audit only. Otherwise the same close emits the dependency-closed Rust subset. The wrapper checks that the Rust root declares exactly the emitted shards and that distinct function rows match `linked_ready`. It compiles a library, never a partial executable. `fragment-metrics.json` records functions, modules, source bytes and archive bytes after rustc succeeds. `profile-fragment.sh` reuses the exact emitted Rust and runtime archive; each `OPT_LEVEL:CGUS` pair measures wall/user/system time, peak RSS and archive bytes. Compare with the same Rust toolchain and scheduler. Neither the fragment nor its profile proves native linking, startup or behavior.

`layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY` checks compiler size and alignment witnesses, not behavior or C ABI. `test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...` audits normally selected tests without executing them. It reports body and dispatch-root readiness separately and saves per-dispatch coverage in `cases/`; duplicate selected IDs and missing case content digests are rejected. Set `BLOOD_BIR_NATIVE_TEST_SELECTION` to the official `blood --json test` receipt for the same targets, run with `BLOOD_TEST_COHORT=0`, `BLOOD_NO_VERDICT_CACHE=1` and `BLOOD_DEV_BACKEND=llvm`, to require matching IDs, names, paths, target, run settings, selector scope and per-case plans (engine, deadline and seed ranges), and a fully executed passing native selection. This does not prove the converted test runner's ABI or behavior. Run these analyses in private workspaces and coordinate whole-application surveys with the audit worker.

## Lowering boundaries

The shared entry points are `lower_checked.blood` and `lower_inventory.blood`. A handler may claim an instruction only after emitting it or proving that it needs no machine work. Solved ownership rows take precedence over legacy operations. The survey must not treat a refused renderer's partial work as a proof.

| Owner | Lowering area |
|---|---|
| `bir` | Shared checked frame and survey wiring |
| `birdrop` | `lower_ownership`, `lower_drop_glue`: checked presence, take, retain and cleanup |
| `birplaces` | `lower_places`, `lower_place_layout`: addresses, projections, views and `inout` |
| `birseq` | `lower_text`, `lower_buffers` and sequence helpers: text, buffers and slices |
| `bircalls` | `lower_calls`, `lower_entry`, `lower_traps`: resolved calls, native entry and traps |
| `birfail` | `lower_failure_dispatch` and helpers: failure and closure ABI, function values and unwind |
| `birval` | `lower_values`, `lower_aggregates`: scalar, aggregate and baked values |
| `birffi` | `lower_ffi` and C ABI helpers: foreign calls, exports, host objects and link arguments |
| `birhost` | `lower_host` and helpers: atomics, process state, threads and TLS |

`birapp` coordinates application closure and emission, `bircheck` coordinates corpus and std tests, `birspeed` measures build cost, and `birfront` maintains the public driver.

- **Layout and ownership.** `RustLayoutBuilder` uses the native type interner and registers linked failure layouts before interning caller frames. Use a `compiler.AbiMemo` for the actual target and module. Values are `Copy` representations of the compiler's physical layouts, including reordered fields, tags and niches. Copying bits is not a retain. `S` names `rt::Slot<T>` in generated code: each `S::<T>::EMPTY` binding creates distinct uninitialized storage. An undefined trivial register needs no storage, but its type is still checked. Managed storage keeps the checked presence rules. `rt::P<T>` carries typed addresses for projections, references and `inout`. Share checked sequence and callable headers; never invent initialized values or Rust references. Blood cleanup follows checked ownership, not Rust `Drop`. Recursive drop worklists copy their disposal payload before release; recursive retain worklists refer to fresh live destination slots. COW retains only elements actually copied to a detached buffer. An owned arena fill retains each copied element, registers a per-element drop for a nonempty slice, and then permits the checked dead-use cleanup of the original initializer. It does not move that initializer into the arena.
- **Frames.** Checked terminal blocks emit directly. Acyclic graphs of up to 64 blocks use lexical control flow if emitted label depth stays within 32. A small checked single-entry suffix with all backedges to one header can use a labeled loop. A small frame can also use labeled blocks if contracting its one proved natural loop leaves an entry-rooted acyclic graph. Edges to the next emitted block can fall through. Other frames keep the dispatch loop. In a larger frame, a bounded natural loop can form one dispatch arm when only its header admits entry and removing the header backedges leaves an acyclic body. One level of disjoint, already-proved child loops can be nested when their contraction leaves an entry-rooted acyclic parent region within the label budget. Edges between a child and its parent remain lexical; only exits from the entire region resume dispatch. A jump chain can share an arm only when each contracted target has one incoming edge and is not the entry. Traps, budget charges and cleanup retain their original BIR positions. Function names retain sanitized compiler labels, and comments retain original labels and checked `UnitSource` positions. Repeated positions may share a comment within a block without changing diagnostic sites.
- **Calls.** Resolved calls use unique closed rows; native declarations, layout definitions and baked constants are shared at crate scope. Calls prepare borrowed `ViewStrAsStr` headers in argument order before evaluating ordinary operands. Indirect calls require matching type identity. They consume a managed argument at a checked unique, nonborrowed last use, with ordinary after-call cleanup. A uniquely defined `StrConst` also passes by value when the pinned ownership check proves it is static: its zero-capacity header needs no retain or drop. Indirect calls that need a runtime-retained argument home are refused. View clones, if needed, must preserve Blood value semantics and be counted in the audit.
- **Register storage.** A trivial scalar with one definition can be a Rust `let` when all its uses are scalar expressions or terminators in the same checked block. Cross-block, address and ownership uses keep typed slot storage. The native comparison scan also keeps operands read only by `TestCheck` diagnostics in slots.
- **Startup and native helpers.** POSIX startup is the default. The executable's `rt::native_program_entry!` adapter consumes real C `argc` and `argv`. Emission and readiness both include the startup wrapper's actual teardown, flush and failure-payload dependencies. Success flushes libc streams, releases the selected program arena, then calls the linked buffer flush; uncaught failure has a separate `_exit(1)` path. A library fragment does not install entry or process state. `BLOOD_B2R_STRICT_ENTRY=0` selects legacy development mode and cannot authorize operations that require native startup. A checked C runtime marker follows the Blood helper selected by the native registry.
- **Foreign ABI.** Matching storage layouts does not establish a C calling convention. Counted slices lend the original pointer and the checked `size_t` length; `@ptr` omits the length. Supported shapes validate foreign tags, marshal C integer widths and stage out parameters before writeback. Checked unpadded scalar records use typed C mirrors with size, alignment and offset checks. Linked host code uses its original C ABI. Unsupported union/padding freeze, aggregate modes, lexical callbacks and Objective-C call shapes remain explicit refusals.
- **Safety and diagnostics.** Raw operations stay in the runtime and FFI adapter, with `// SAFETY:` comments documenting the compiler guarantees. Generated Rust forbids `unsafe`. The runtime is internal to compiler-checked programs, not a safe general-purpose Rust pointer API. Source-located traps use the compiler's blame identity and diagnostic address. Quiet trap probes with `BLOOD_BACKTRACE=0` compare status and the primary diagnostic; the Rust runtime does not reproduce native backtrace frames or process-wide crash signal diagnostics.

This is not an implementation of every closed BIR shape. Refuse unsupported operations or missing or contradictory facts with a concrete reason and source location. Neither a refusal-suite pass nor a compiled fragment establishes application acceptance: run the public command on unmodified input and compare its actual linked executable against the native reference.
