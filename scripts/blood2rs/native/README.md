# Blood-native blood2rs

Start with [Convert a Blood project](#convert-a-blood-project). By default,
`blood2rs convert` asks the pinned, patched Blood compiler for closed checked
BIR and generates a Cargo project. With `--build`, it also compiles and links
the generated Rust. The driver and BIR emitter are written in Blood and do not
invoke the Python converter or the older Surface and facts readers.

The separate [Stage guide](stage/DIRECT_CONVERSION.md) covers the earlier
source/facts route. This document also preserves its reader and emitter
milestones.

For executable-level conformance, use the [Switchblade oracle](compare/README.md)
and the [standalone Blood corpus](corpus/README.md).

## Input and boundaries

The pinned Blood compiler supplies two independently versioned projections:

- The real Surface parser's declarations, types, expression and pattern arenas
  (wire v1 in wire.blood; the compiler-side adapter is
  compiler/native_surface.blood.in).
- Typed and checked facts (compiler-facts schema 2, compatible version 1).
  Source-value type inference is preferred to incidental CFG temporary types.
  Calls and intrinsics use resolved checked compiler evidence, not a bare
  method name. Functions need a complete checked-body record. When present,
  the compiler's decoded string and typed floating literal bits are used
  directly, rather than approximating the original literal spelling.

Both reports must refer to the same source path and exact SHA-256 bytes.
The native CLI independently hashes the input, verifies arena IDs and spans,
rejects missing/ambiguous/unsupported constructs, and writes only if the
complete requested dependency closure is emitted. Use a fresh output path.
The emitter closes over parsed declarations across the files in the
manifest. The target-stage tool selects and checks the source dependency
closure, exports raw reports and records their digests. Native manifest mode
independently recomputes the staged workspace digest (all .blood and
package.lock files, including package/workspace manifests) and verifies the
two report digests, source paths/hash, UTF-8 spans, body and exact caller
identity. Arena IDs and semantic coordinates are rebased into disjoint
ranges. Ambiguous names fail; uniquely resolved names with colliding Rust
identifiers receive deterministic disambiguated identifiers. Diagnostics retain
the original source path and byte range. The supported manifest path spelling
is printable ASCII with no symlinks; other spellings fail rather than change
the workspace digest algorithm.

The compiler adapter is part of the isolated pinned compiler-facts
experiment, not a change to the upstream repository or a new language
specification. It preserves the pinned compiler's syntax, checked semantics
and source provenance. See the surrounding compiler-facts experiment
documentation for the producer patch, pin, build and license.

The next additive Surface projection also supplies the compiler's canonical
declared binding (surface_binding), attached declaration/field/variant docs,
explicit overflow mode, comprehension, assertion, and TailLoop/Recur
state and control nodes. The original v2 reader has built successfully
and was used for the actual Pose and Segment tests below. Its SHA-256
is 3c18f1cc4682e37c1e71b53a4150578c3b96b2f885be7820395ac6ba6ca54130;
the pinned compiler build patch SHA-256 is
0d590a45a75af1c63933bcac994d1b370504966b6b7bcec60828453ebd523d17.
The additive v2.1 Surface adapter was selfbuilt separately and
used for real syntax reprojection of all five Spring source files (see
the v18 evidence below). Older Surface reports omit these optional fields. The native reader
can recover an ambiguous dotted canonical name only from an exact checked
declaration anchor, otherwise it refuses; it does not infer a namespace from
a suffix. Overflow attributes without explicit mode are refused. Captured
Blood doc comments are retained as source docs; code examples in them are
not translated or claimed as Rust doctests. Allocation-budget attributes
are not a proof that Rust retains the same allocation count. Export ABI
and returned views require separate lowering and are refused. Fixed-width
integer/float records with a checked `@repr(C)` or `@repr(C, nopad)` Contract
emit `#[repr(C)]` and compile-time Rust assertions for size, alignment and
all field offsets. This does not authorize passing records to native code;
ABI derivation artifacts, pointers, non-scalar fields and alignment overrides
are not implemented by this rule. `tests/ffi_layout_compare.sh` uses the real
readers and runs both positive layouts and contradictory-Contract controls.


## Convert a Blood project

Build the Blood driver as described below. Then build the patched compiler bundle
once (the pinned compiler, its matching sealed std store, and the Rust runtime).
Setup keeps only that bundle; its temporary compiler checkout and build cache are removed:

```sh
./bir/build.sh "$(command -v blood)" "$BLOOD_SRC" /absolute/new-bir-toolchain
```

On the shared Mac, run that setup under `heavy` and set `BLOOD_BIR_HEAVY` to
its absolute path for subsequent conversions. Do not wrap a conversion already
configured to schedule its individual compiler and Cargo steps.

```sh
export BLOOD2RS_BIR=/absolute/new-bir-toolchain/blood-bir
blood2rs convert PROJECT --entry package.main --out NEW_DIR --build
```

For the macOS arm64 acceptance run, use the unmodified
[pinned Switchblade v0.1.25 checkout](https://github.com/anomalyco/switchblade/tree/2398cb866bc79787ecbebb255540b96c3591e1c4) and a cache
that already contains its locked dependencies. Run the same command with
`--entry switchblade.main`; use the executable reported by Cargo for the
[behavior check](compare/README.md). Do not edit the checkout or generated
Rust between conversion, build, and comparison.

The default route is `bir` (`--route bir` is equivalent). Pass a Blood workspace
root or standalone package directory. The driver copies it without editing its
manifests, mounts the copied compiler-specific std store and frozen packages,
and asks the patched compiler for checked Rust and the ordered native link
inputs. Native objects are compiled with the pinned compiler's original native
source and header checks. Cargo's `build.rs` links those retained objects; it
never invokes the Blood executable at program runtime. The generated Rust is
not rewritten. An unsupported close is reported by the compiler and does not
publish a Cargo manifest. The compiler checks the workspace's toolchain pin
without access to other installed Blood versions or permission to install one.
A complete query-v2 compiler refusal is also saved
unchanged as `NEW_DIR/bir-refusal.json`. On success `--build` prints the
executable reported by Cargo (normally `NEW_DIR/target/debug/blood2rs-output`)
and saves `NEW_DIR/cargo-build.jsonl`. If Cargo reports a failed build, its
complete diagnostic stream is saved as `NEW_DIR/cargo-failure.jsonl`, separate
from compiler refusals. Omit `--build` to produce only the Cargo project. Run Cargo from `NEW_DIR`
for later builds so it discovers the compiler-selected linker config. The Cargo
target must match the native layout requested from Blood (macOS or GNU Linux);
a linker override is refused for native inputs. Cargo uses the macOS deployment
floor and SDK root from the compiler's native link receipt when available.
Older compilers without either field warn and leave that setting to Cargo.
To change or recompile the native sources,
rerun conversion; Cargo rebuilds Rust and links the validated native objects.

`BLOOD2RS_BIR_RT` and `BLOOD2RS_STD_STORE` may override the bundled runtime and
sealed std store for development. `BLOOD2RS_STD_STORE=0` disables the store for
projects already declaring their own local `std` member. The std store must
match the patched compiler, not just its public `0.0.28` version number.
`BLOOD2RS_PKG_CACHE` can name an existing offline cache for the project's lock.
`BLOOD2RS_CARGO` overrides Cargo. The build script rebases retained objects and
staged `-L` search paths within the Cargo project. Paths outside the export and
other literal linker options still refer to the original native environment.

## Alternate source/facts route

```sh
BLOOD2RS_SYNTAX=/absolute/blood-syntax \
BLOOD2RS_FACTS=/absolute/blood-facts \
BLOOD2RS_STD=/absolute/pinned-blood-source/std \
  blood2rs convert PROJECT --route source --entry package.main --out NEW_DIR --build
```

`NEW_DIR` must be fresh and outside `PROJECT`. Set `BLOOD2RS_STD` if the
project has no `std/`, and optionally override `blood` (pinned to 0.0.28) or
Cargo through `BLOOD2RS_BLOOD` and `BLOOD2RS_CARGO`. The driver hashes the
staged workspace and reader inputs; it reads facts only for files reached
through compiler reference anchors joined to declaration IDs. Use
[`compiler/build_driver_facts.sh`](compiler/build_driver_facts.sh) for the
r3b reader with explicit owner and target IDs on each reference. The driver
checks both IDs against the contracts; legacy r3b reports use exact anchors.

The current executable wrapper handles zero-argument `u8` and unit entries.
`audit.json` records the compiler cone size separately from the declarations
reached by Rust lowering, and separates direct refusals from blocked
dependents. `--build` runs Cargo offline;
`BLOOD2RS_HEME` locates any required Heme crates. Locked packages are checked
with `blood pkg fetch --offline --frozen` in a private copy of the existing
package cache; `BLOOD2RS_PKG_CACHE` can name that input cache. On macOS
arm64, `BLOOD2RS_NATIVE_LINK` points to the compiler's `blood-native-link`
reader and enables the resolved native inputs in Cargo.

## Build and run

From this directory, with the official pinned Blood toolchain:

```sh
blood check --offline
blood build --offline --dev -o /tmp/blood2rs-native
```

Produce the two reports with the same locally built patched compiler reader.
Use separate, disposable compiler databases and an exact checked checkout:

```sh
blood-facts-v2 CHECKOUT /tmp/facts-db libs/ui/spring.blood --syntax > syntax.json
blood-facts-v2 CHECKOUT /tmp/facts-db libs/ui/spring.blood > facts.json
/tmp/blood2rs-native CHECKOUT/libs/ui/spring.blood syntax.json facts.json out.rs ui.motion.finite_pose
```

For a checked dependency closure, use the target-stage native export and
manifest mode (required to bind the entire workspace rather than a single
source). The exporter is the pinned locally built reader, not a new parser.

```sh
python3 ../target.py --source SWITCHBLADE --target ../targets/switchblade-pose.json \
  --blood PINNED_BLOOD_SOURCE --compiler "$(command -v blood)" \
  --out NEW_STAGE --export-only --exporter /tmp/blood-facts-v2
/tmp/blood2rs-native --manifest NEW_STAGE/native/manifest.json out.rs ui.motion.finite_pose
```

The prepared r3b facts exporter can be extended with
`compiler/build_deep_type_facts_reader.sh BLOOD PREPARED_R3B_SRC NEW_OUT`.
This optional reader follows longer resolved signature slot paths when
spelling typed and checked facts. It still reports an absent spelling if
any hop cannot be resolved. Re-export the manifest with the same reader
binary for every facts report; do not substitute guessed type arguments.
`tests/deep_type_facts.sh` compares the original and extended readers on
a cross-file type dependency chain.

`compiler/build_thin_forwarding_facts_reader.sh BLOOD PREPARED_R3B_SRC NEW_OUT`
projects a proof for capture-free scalar forwarding stubs. The exporter
checks every instruction in the stub: a load from each formal, one direct
monomorphic slot call using those values in order, and return of that call's
result. The converter joins the typed and checked proofs to the physical
function name, the resolved internal function's Contract, and the exact
record-field input temp. A plain nested call observation is not sufficient.
`tests/thin_functions.sh` accepts the extended reader as its optional final
argument and checks successful conversion plus missing and contradictory
proofs. Capturing closures, borrowed or effectful signatures, and foreign
functions are not part of this rule.

`compiler/build_impl_facts_reader.sh BLOOD PREPARED_R3B_SRC NEW_OUT --literal-derives`
adds checked proofs for spanless derived methods whose entire body returns a
text literal. For a checked Copy C-layout record and a qualified single-method
trait taking `Option<Self>` by view, the converter binds the generated impl,
nominal, and trait Contracts to both literal receipts and emits the actual
Rust trait implementation. The method preserves the compiler-produced text
byte for byte. This covers the C declaration method on supported scalar
records; it does not add SIMD layouts or evaluate a deriver inside the
converter. `tests/literal_derives.sh` checks a custom deriver and refusal of
missing, duplicate, and contradictory evidence.

For short vectors stored in a C-layout record, use the `simd-layout-v28`
Surface projection and the impl facts reader's `--simd-layout` option.
The lowering joins the physical lane spelling, packed checked type tree,
and the compiler's macOS arm64 record layout plan. Rust assertions check
record offsets, size and alignment, as well as vector or vector-array field
size and alignment. The Heme runtime carriers preserve memory bytes,
including binary16 bits, but are **not** foreign by-value vector ABI types.
This rule does not lower vector values in expressions or function signatures.
`tests/c_simd_layouts.sh` checks the layout against Blood and Clang and
exercises missing and contradictory evidence.

Whole-Vec mutable walks with a plain binder and straight-line Copy assignments
join the checked buffer-to-slice loan, counted cursor, splice, and element
writes before lowering to `iter_mut()`. `tests/mut_vec_walks.sh` covers scalar
and field writes, empty walks, and malformed ownership evidence. Branching
bodies and reads through the mutable binder are outside this rule.

Source calls to a nominal's derived `std.Hash.hash` use the runtime Blood
Hash implementation only after checking both witness graphs, the impl and
trait Contracts, and the actual argument temp or borrowed place.
`tests/derived_hash_calls.sh` checks call parity and witness refusals.

The impl facts reader's `--record-json` option retains typed and Access-solved
signatures for compiler-generated derive methods. For `std.Json`, the source
route joins all four methods and their trait and nominal Contracts. It lowers
plain records of one to five supported scalar fields, with required fields or
checked literal defaults. The generated implementation keeps the declaration-
order prefix, single-pass fallback and Blood's cursor and error semantics. It
uses the translated Heme JSON reader/writer primitives, not a different
serializer. An explicit `@std.Json(omit_empty: true)` on text fields is
supported only when its physical spelling, resolved attribute owner, and
checked field digest agree. Other field policies, computed defaults, enums,
and wider records still refuse. `tests/plain_json_records.sh` checks both
execution paths and missing or contradictory receipts.

For incremental coverage, ask the same native emitter to audit a checked
manifest without writing a Rust file. Specify roots or omit them to attempt
all parsed declarations in that manifest:

```sh
/tmp/blood2rs-native --audit NEW_STAGE/native/manifest.json audit.json ui.motion.finite_pose
/tmp/blood2rs-native --audit NEW_STAGE/native/manifest.json audit-all.json
```

The report distinguishes all parsed declarations, selected dependencies,
emitted declarations, and diagnostics with source paths/byte ranges. It
records rust_verified=false: emission does not prove the generated Rust
builds or behaves equivalently. Exit 1 retains a useful audit report but
never counts a refused emission as success.

Single-file raw report mode is useful for isolated fixtures, but does not
attest the rest of a workspace. A manifest is not a signed attestation of
the compiler: trust the pinned exporter and target-stage process that created
it. Files must remain quiescent while converting. The workspace hash is
checked before and after generation.

### Native package linkage (macOS arm64)

In a disposable copy of the pinned Blood compiler, copy
`compiler/native_link_report.blood.in` into `compiler/drive/native_link_report.blood`
and build `blood.drive.b2r_native_link_main` as the `blood-native-link`
executable. This reuses Blood's offline package resolver and symbol gates:
it does not reparse manifests or select a legacy native archive by name.
Run it from an absolute checkout root with a relative entry source path:

```sh
blood-native-link "$CHECKOUT" "$ENTRY_SOURCE" macos-arm64 > resolved-link.json
blood2rs-native --native-build-script resolved-link.json NEW_BUILD_RS
```

Use `NEW_BUILD_RS` as the executable package's `build.rs`. Set
`DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` for Xcode.
Keep the checkout and locked package cache quiescent. Like the facts
report, the link JSON is trusted pinned-reader output, not a format for
handwritten build instructions. The emitted script compiles each C or
Objective-C translation unit with its own package's flags and include
directories, then links the declared native libraries and frameworks. It
refuses unimplemented flags and source kinds. It does not generate callbacks,
translate extern service calls, or package independently compiled Metal assets.

This is not the default Heme generation path.

## Verification

- Official Blood 0.0.28 checked and built the native converter with all
  errors enabled. Native v6 build completed in 11.3s in the tested Linux
  environment (warm cache, one build worker).
- `tests/text_adapters.sh` replays real r3b batch evidence for the paired
  `tests/text_adapters.blood` fixture. It audits and generates standard text,
  byte, and numeric adapters, compiles the unedited declarations, and checks import-time
  refusal at the call span for missing or contradictory definition, dispatch,
  and Access evidence. Capture with `blood-facts WORK FRESH_DB --batch app/fixture.blood`;
  `WORK` is a disposable workspace with members `app` and the pinned `std`,
  `app/fixture.blood` is the exact fixture, and `app/package.blood` declares
  `Package { name: "text-adapters", entry: "text_adapters.main", caps: [] }`.
  Run the Blood fixture tests separately for the reference observations.
- The [Blood-native regression runner](tests/regression/README.md) checks
  all 34 historical refusal controls and runs real checked Blood programs
  both natively and as emitted Rust. It replaces the old synthetic Python
  smoke scripts.
- tests/smoke_real.sh exercises the pinned latest Switchblade (v0.1.25,
  2398cb866bc79787ecbebb255540b96c3591e1c4) stage of finite_pose and Pose,
  with real compiler-projected syntax/facts and Rust tests. This test is
  executed against the integrated native compiler-facts reader: actual
  manifest input selected and emitted both declarations with zero diagnostics;
  the unedited Rust compiled with official Rust 1.100.1 and two tests passed.
  Six exact bitwise rows matched the pinned Blood reference.

```sh
tests/smoke_real.sh /tmp/blood-facts-v2 /tmp/blood2rs-native   "$(command -v rustc)" STAGED_SWITCHBLADE_ROOT /tmp/fresh-real-result
```

## Supported-rule scope and limitations

The emitter contains rules for primitive arithmetic and checked scalar
casts, Copy structs/enums and patterns, functions, constants, tuples,
Option construction/fallback, local bindings, branches, ordinary loops
over ranges and Copy values, the optional v2.1 Copy-state tail-loop
syntax, selected exact float and ASCII text routines.
These rules still require real compiler-driven differential tests; a
successful compiler check of the converter is not a coverage measurement.

The reader's current type-only source file limitation (no body or call
facts) is also a limitation for manifests that include such files; a future
reader must attest checked header declarations as well. It refuses unknown
calls, generic declarations, effect and failure
contracts, returned views/slices requiring lifetime lowering, non-Copy
arguments without exact checked binder (and take-release for moves from
places), borrowed owned-value escapes, non-Copy match scrutinees, unsupported
attributes, unknown types and unsupported syntax. Rust borrowing is checked
again when the emitted code compiles; the compiler's loan/release rows
do not by themselves prove a clone or borrowing transformation correct.
Transcendental functions such as Blood's sin/cos/exp/log are independently
implemented and differ from Rust's platform libm. The native emitter now
routes exact, compiler-resolved supported `std.f32.*` and `std.f64.*`
symbols to the existing Heme `heme-math` port of the pinned Blood algorithms.
No platform libm substitution is attempted; actual Spring exp/sin/cos
parity is tested below, while the other explicit runtime mappings still
need workload-specific tests. Qualified constant slots are joined against
the exact checked compiler identity rather than guessed path prefixes.

Plain struct derives have precise existing-runtime lowerings:
Blood `Eq` maps to Rust `PartialEq`, not a false reflexivity guarantee
for floats; `Show` emits a `Display` implementation using Heme's
`Shown`/shortest decimal formatting and `Hash` uses Heme's Blood
`Hash` trait and exact FNV folding. The compiler-projected field type
and checked closure must support the corresponding derive. Unknown
field types or overrides are refused; old reader field attributes
are guarded by conservatively counting attribute markers in the
authenticated declaration span. This may refuse a comment with an
extra marker, rather than silently dropping an override. Generic and
enum Show/Hash overrides are not supported here. The emitted Rust forbids
unsafe in its own crate; the existing Heme runtime dependency itself
contains lower-level unsafe code and has separate verification obligations.

Generated audit reports list `runtime_crates` (empty for the core
standalone subset, optionally `heme-math`, `heme-rt`). When nonempty link
the corresponding exact Heme checkout's path dependencies, for example:

```toml
[dependencies]
heme-math = { path = "/path/to/pinned/heme/crates/heme-math" }
heme-rt = { path = "/path/to/pinned/heme/crates/heme-rt" }
```

Use only entries listed in the audit. The generated Rust source needs
no edits; the tests also link actual official-Rust release rlibs and
record their hashes. Compiler facts are necessary but not a proof of Rust
observational equivalence. There is no claim of complete Switchblade or
Heme generation, bitwise all-input equivalence, or formal verification.

### Actual-source motion reference

The nine-declaration Switchblade segment stage also supports a native
reference executable. tests/spring_oracle.sh copies the exact staged
source bytes and appends just a probe entrypoint to the copy. On official
Blood 0.0.28 it produces 27 rows covering finite_pose, rest_segment,
hypot_f32 and taper_pose (large/small inputs, NaN, infinity, signed zero,
and taper boundaries). tests/spring_compare.sh appends a corresponding
probe to the unedited emitted Rust and requires byte-identical output for
these rows. The actual native compiler-facts reader built and emitted the real
Surface/facts reports. Native generation from this hashed workspace
manifest selected and emitted 9/9 declarations with zero diagnostics.
Official Rust 1.100.1 compiled the untouched generated Rust; all 27/27
exact rows matched the official Blood 0.0.28 native executable,
including signed zero and non-finite fallback inputs. This is a
finite differential test, not proof of all-input equivalence.
The reader is the earlier v2 build; the optional next-projector fields
are not yet present in that executable.

### Actual-source RK4 numerical reference

A second real compilation used the already checked full Switchblade
`libs/ui/spring_tests.blood` v0.1.25 report, whose producer's wrapper
verified the workspace, source SHA-256 and checked payload. Native conversion
from that complete source's actual manifest emitted six declarations:
`near`, `accel`, `rk4`, `checkpoint`, `DT` and the checked Copy struct
`Rk`. No diagnostics. `tests/rk4_compare.sh` builds and runs the original
source under official Blood 0.0.28, only renaming the private oracle copy
of the test module (normal build excludes `*_tests.blood`) and appending a probe
after the untouched original bytes. The generated Rust is unedited;
a matching probe is appended and compiled under official Rust 1.100.1
with `-O`. The two outputs match byte-for-byte on 23 observations:
six `near` inputs, six checkpoint indices, five acceleration/RK4 inputs,
five 75-step repeated RK4 trajectories, and the `DT` constant. Together
with the earlier independent nine-declaration Segment scenario this is
15 emitted source declarations and 50 exact output rows, not full
Switchblade functionality, proof of equivalence, or coverage of every input.

```sh
tests/rk4_compare.sh "$(command -v blood)" "$(command -v rustc)" \
    STAGED_SPRING_WORKSPACE GENERATED_RS /tmp/fresh-rk4-compare
```


### Actual full Spring audit and runtime-backed numerical execution

The real five-file Switchblade v0.1.25 source workspace has SHA-256
`3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e`.
The original real v2 compiler reports have manifest SHA-256
`59eb1f4fb289ad9a4afb547c93ccd8d2cdffdc43c50549891720fd69574c2c50`.

With the v16 converter (before runtime and qualified-constant support),
the full audit selected 81 declarations, locally emitted 50, and had
31 refusals. This does not mean 50 declarations compiled. Pruning
transitively blocked roots using compiler references selected 19 actual
declarations, all emitted and compiled together in one untouched Rust
module. `tests/spring_full_compare.sh` verified 62 exact output rows:
the earlier 50 distinct observations plus 12 more for TAU/MAX_DURATION,
all Form time-scale branches, and FNV arithmetic. The two stdout files
had identical SHA-256
`c7d47e7f24253b6fb51bd3174690e5cbcec4d5974bd4fb89cf33dc96c59e453c`.

With v17's pinned math/runtime, derive and exact qualified const rules,
the same real full manifest locally emitted 57/81 declarations with
24 refusals. These are eight still-unprojected old-reader loop bodies
and sixteen still-unprojected test items; the optional v2.1 reader is
a separate build, not assumed available. The compiler-reference closure
of the supported roots selected 55 actual declarations; all 55 emitted
with zero diagnostics and compiled as one untouched Rust module with
official Rust 1.100.1, optimization `-O`, and actual pinned Heme release
runtime rlibs. `tests/spring_runtime_compare.sh` ran official Blood and
the generated Rust against the same inputs; all 2,050 output rows were
exactly identical, including 1,800 individual upstream closed-form
pose vectors and their original pinned FNV hash 12538169596750660875.
The remaining rows exercise signed zero/NaN/infinity and midpoint
Show/Hash/Eq, all token dispatch cases, motion envelopes/retarget,
mutable advancement, and frame-rate-dependent trajectories. The
original source bytes were retained on private oracle copies and only
probe entrypoints appended. Rust source was never changed, only a probe
appended. Both stdout SHA-256 values:
`14b0ac09c9af1a71eeb83527a5db2af55bcae8d964eecafcb7df7dc670779b4b`.
Generated Rust SHA-256:
`f478f37381d8e0156db9530bfe9a719b142ee43b84fddc4b1f787cdf1b9b0dc3`.

The 2,050 rows are an actual differential, including the upstream
pinned pose hash, not proof of all inputs, allocation-budget equivalence
or completion of the full application. The reference harness invokes
the original `pose_hash` on the Blood side; the Rust probe computes the
same fold using emitted functions rather than falsely claiming the
still-unprojected function was translated.

### Actual all non-test Spring translation (v18 + v2.1 syntax)

The official pinned compiler v2.1 selfbuild succeeded. Independently
reprojecting only syntax via `compiler/reproject_syntax.py
--combined-reader` preserved every original v2 semantic report byte
for byte. The unchanged five-file workspace audit now emits 65/81
declarations, with only the 16 original test items still unprojected.
All 65 non-test declarations, including the eight loop implementations,
emit together with zero diagnostics and compile unedited using official
Rust 1.100.1 -O and pinned Heme runtime rlibs.

`tests/spring_loops_compare.sh` appends only entrypoints/probes to
private copies; it invokes the actual new emitted loop functions rather
than reimplementing them in the Rust probe. The 2,050 previous reference
observations also agree with this single 65-declaration Rust module.
The 218 additional rows cover settlement, tails, mutable motion
advancement, RK4 error, frame trajectories and the two exact original
upstream pinned hashes (pose_hash and token_curves_hash). All 2,268
observations match byte for byte. These are sampled/regression results,
not a universal equivalence proof or a full application port.

- Source workspace SHA-256: `3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e`
- Original v2 semantic reader SHA-256: `3c18f1cc4682e37c1e71b53a4150578c3b96b2f885be7820395ac6ba6ca54130`
- v2.1 syntax reader SHA-256: `37151d24debd1df410379b9fbc1de25b2652504b76d559bcaae4a024969b2884`
- Unmodified generated Rust SHA-256: `89fdd3751c2d2780175da302d7b6c34ebf3885533acc03e6706b8c0157b08475`
- Identical comparison stdout SHA-256: `0e69a519c19cdac51c81c33b8c78dac10408650140ff5ab9791ab846b7a8f788`
- Actual emitted pose hash: `12538169596750660875`
- Actual emitted token curves hash: `409264826125514849`

### Independent syntax reader and ordinary upstream test items (v18)

The compiler's actual `SurfaceItemKind.Test` supplies a test body root
and written title, parameters, property flag and optional guard. The
next Surface adapter projects ordinary test items using that root;
the native emitter keeps the exact canonical title as the checked
body lookup key and emits a deterministic Rust `#[test]` function.
Parameterized, property and guarded test forms are refused (rather than
translated as ordinary tests). The actual old five-file Spring facts
already attest all 16 checked upstream test body/declaration anchors,
but the actual old syntax reader did not project their roots. The
native v18 implementation itself was checked and built by official
Blood; a synthetic test-item wire compiled and executed as a real Rust
test, while an unprojectable property test and a missing checked body
were refused. This is not yet evidence that every real test compiles.

To avoid rebuilding the compiler's entire semantic query reader when
only Surface projection changes, `compiler/build_syntax_reader.sh`
prepares and builds a separate exact pinned parser source cone and
`blood.drive.native_syntax_main`. The original semantic reader and
database are not changed. The optional full-source fallback is a
different fresh directory. The build records pin, source hashes and
actual binary digest. The small parser stage was prepared using a
verified Git archive (33 MiB), but its initial native build could
not load complete compiler header dependencies. The separate private full-source/cache copy then built successfully
with the additional Test projection. The executable has SHA-256
`a9b7c20abf4aeec0018d16b176ccf382f57fef619849ebe2eb41c32b6083a605`.
No semantic reader was rebuilt or modified by this parser-only build.

```sh
# Prepare the isolated source archive, then resume compilation when resources allow.
BLOOD_SYNTAX_PREPARE_ONLY=1 compiler/build_syntax_reader_from_combined.sh \
  "$(command -v blood)" PINNED_BLOOD_CHECKOUT VERIFIED_V2_1_FULL_PATCH /tmp/source-check
# The actual verified warm build used a private copied v2.1 build cache and explicit DB.
# The optional cache-free invocation reconstructs identical source but may be slower.
compiler/build_syntax_reader_from_combined.sh \
  "$(command -v blood)" PINNED_BLOOD_CHECKOUT VERIFIED_V2_1_FULL_PATCH /tmp/fresh-native-syntax \
  DORMANT_VERIFIED_V2_1_CACHE RELATIVE_DB_PATH_WITHIN_CACHE

# Existing checked reports remain byte-identical; reproject source using the
# newly built actual pinned syntax executable. Do not infer source AST roots
# from semantic ranges or fabricate typed rows.
python3 compiler/reproject_syntax.py --manifest ORIGINAL_MANIFEST \
    --reader /tmp/fresh-native-syntax/blood-syntax --out /tmp/new-syntax-reports
tests/run_all_tests.sh /tmp/blood2rs-native "$(command -v rustc)" \
    /tmp/new-syntax-reports/manifest.json PINNED_DEV_RUNTIME_RLIB_ROOT /tmp/actual-native-tests
```

Split manifests preserve the original legacy `exporter_sha256` as the
semantic reader's identity and add separate
`semantic_exporter_sha256` and `syntax_exporter_sha256` fields.
The native audit records both. Old combined manifests remain supported
with both identities equal to the original digest. The orchestration
checks full workspace/source SHA, old raw syntax and facts hashes,
new actual parser arena identity, and each actual projected test's
checked declaration/body anchor. Any changed known source coordinate
is refused. This wrapper identity preflight also ran on the complete
real old 5-file Spring manifest and refused an altered span; no new
syntax rows were invented. The digests bind a trusted build receipt and
input artifacts, not a signed authenticity proof.

### Full Spring: all 81 declarations and all 16 original test items

The independent compiler parser entrypoint was selfbuilt with the official
Blood 0.0.28 toolchain, pinned source c3b7430d145ebedb7248e0b92a86780d14c8c211,
v2.1 full compiler patch SHA-256
`af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56`,
the eleven-line additional Test projection and the independent
`native_syntax_main` entry. The exact v2.1 wire from the patch, not
consumer-only fields from the newer translator, is used to project syntax.
The verified warm build used a private copied compiler source/DB/cache.
The original semantic reader, source and build cache were not modified.
The fresh prepare-only recipe recreated all 3,220 actual build files
(excluding Git metadata) byte for byte. A cache-free full native build
from that new source was not rerun; the verified native parser build
used the separately copied warm DB/cache.

The parser reads original source bytes, calls the actual compiler Surface
parser and emits JSON. The compiler facts reader independently checks
the unchanged workspace and provides typed, checked, resolved and
ownership facts; it is not the parser-only executable. The consumer
loads the checked manifest and both projections directly in the
Blood-native executable. There is no Python call in the Rust emitter.
At this earlier interpreter/reader milestone Python was used for
source/dependency staging and compiler invocation, SHA/identity verification
and test orchestration. The normal four-scope combined route linked above
now uses Blood for those steps. Both
compiler/parser outputs and the generation are real Blood code.

All five untouched upstream files from Switchblade v0.1.25
2398cb866bc79787ecbebb255540b96c3591e1c4 were reprojected. All 81/81
declarations (65 non-test, 16 ordinary test) emitted together with no
diagnostics. The official Rust 1.100.1 optimized `rustc --test` build
compiled that single unmodified generated Rust module, and all 16/16
original tests passed (0 failed, 0 ignored). This was repeated with
both the actual original v2 semantic receipts and the new independently
checked v2.1 semantic receipts; generated Rust was byte-identical.
`tests/verify_test_identities.py` additionally joins every actual
compiler-checked test title/body anchor to the emitted Rust test doc/ID,
its actual harness listing, and its passing execution. This is a strict
one-to-one identity/result check for all 16 original test titles.

The generated module forbids unsafe code. Its only Heme runtime references
in this workload are `heme_math::single::{sin, cos, exp}` and
`heme_rt::{Hash, Hash::hash, Shown, shown_piece!}`, using the pinned
existing implementations, plus ordinary Rust primitives/std library.
The independent test harness links the pinned dev/unwind rlibs rather
than a built-in fallback, so a failing Rust assertion fails the run.
These functional tests do not claim formal equivalence or the original
allocation budgets as proved Rust guarantees.

- Original checked workspace SHA-256: `3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e`
- New semantic v2.1 reader SHA-256: `37151d24debd1df410379b9fbc1de25b2652504b76d559bcaae4a024969b2884`
- Independent parser SHA-256: `a9b7c20abf4aeec0018d16b176ccf382f57fef619849ebe2eb41c32b6083a605`
- Actual new-semantic split manifest SHA-256: `1e6dcae22f64b4ff2d7d004b877b5e7e57b8c451da932402578b5c7feba40bc3`
- Generated Rust SHA-256: `2c69a5ec23803b5cc96c23defb0295edf62bd8c95136429912207411fcfd97a9`
- New-semantic one-to-one test identity report SHA-256: `068d7f0c78afd7879c770da37d931267f155fd6acc64050c2919e4e054fc397e`

The native translator now distinguishes duplicate file-private canonical
bindings by verified file identity, and uses declaration context when
lowering an explicitly written type in a provider's signature or field.
The generated Rust spelling namespace is separate from the source
namespace. The earlier synthetic verifier exercised two same-canonical
private function bodies, explicit file-qualified roots, and refusal of
ambiguous or missing checked bodies; the unchanged full Spring
81-declaration integration has
also been rerun successfully with this resolver.

The v20 follow-up removes even a unique other-file private fallback:
private compiler origins are bound to their own verified file. A
synthetic missing-own-private regression now refuses to emit rather than
silently using another file's only private body. Blood check/build and
the complete actual v2.1 Spring manifest were rerun: 81/81 emitted and
16/16 original Rust tests passed, with the entire generated module
byte-identical to the preceding verified v19b output. The official Blood
CLI `test ui.motion_tests ui.spring_tests --list --offline` independently
listed all 16 canonical original titles as direct tests; all 16 match
the compiler-checked source test identities, Rust docs, IDs and actual
Rust passing results. The optional final ORIGINAL_BLOOD_TEST_LIST
argument to `tests/verify_test_identities.py` verifies this additional
identity receipt. Listing is not claimed as original-test execution.


## Historical single-entry target workflow

The earlier target-native workflow used the v2.1 semantic reader and
independent parser. See [Convert a Blood project](#convert-a-blood-project)
for the current public command. In the pinned original five-file Spring
export, both v19b and the hardened v20 native emitter passed the complete
wrapper: all 81 selected original
declarations emitted into **one** unchanged Rust module, official Cargo
check passed, original Rust harness 16/16 tests passed, and a separate
official Blood native execution of all 16 original named tests passed
with no cached verdicts. The original checked names must map one-to-one
through the generated test docs/identifiers and actual Rust pass list.
With v20, the generated module SHA-256 remained
`2c69a5ec23803b5cc96c23defb0295edf62bd8c95136429912207411fcfd97a9`.
This is a tested pure source closure, not a formal equivalence proof,
whole Switchblade build, or execution of its host entry. This describes the earlier v20 functional checkpoint; it did not yet
project allocation-budget arguments. The new budget-aware workflow below
uses independently projected current compiler evidence.


## Current checked allocation-budget workflow

The independent budget syntax reader now retains the real original
SurfaceAttrArg key and expression ID. It was selfbuilt with the official
Blood toolchain from the pinned v2.1 compiler plus the exact producer-only
budget wire extension and independent parser entry. Independent verification
checks the complete original source/arena identity and confirms all 16
budget arguments in the Spring scope and 21 in Matcher (37 actual links;
all specify max_heap_allocs 0). Old reports had only candidate literal
spans; they would refuse and are not reinterpreted as links. Existing non-
budget projection fields and arena IDs match the previous reader.

The actual v21d checked Spring run through target_native.py using v2.2
semantic batch data, the new parser and the Blood-native emitter emitted
all 81 original declarations unchanged into one Rust module. The official
Rust and Blood execution gates both passed all 16 exact original test
identities; the 16 original function budget annotations match 16 emitted
test-only guards. Generated module SHA-256
11182edc38e1fd272cfee0506e72313b68e1085b112ac2c112a07840e099dd69.
Independent optimized Rust controls demonstrated measured zero/one
allocation positives, a deliberate max-zero allocating test actually
failed, and malformed/missing/contradictory projections were refused.
Production code omits both Counting allocator and guard. This does not
measure invocation coverage or prove production trap equivalence, timing
or unsupported resource contracts.


The Matcher-oriented generic focused regression uses a real pinned
compiler parser AST but explicitly synthetic semantic receipts. Actual
optimized Rust passes a 14-declaration fixture covering closed written
integer/bool/unit-variant field defaults, Copy struct update, direct
Copy pattern-binding if, checked Copy for/else via a native Rust labeled
block, unit statement-loop break, fixed-array mutation, checked integer
min/max/clamp, compiler bit-exact escaped byte literals, pinned simple
Unicode lowercase and byte-range search. Borrowed str comparisons and
byte search execute without any counted allocations in that test. Folded
integer min/max require the exact pinned Std item anchor, checked integer
comparison and settled result. A source `while` can lower into four typed
expressions sharing one span (unit, Never, Never, unit); the converter
recognizes this pinned resolver shape only with exact IDs and checked
unit/break receipts. For a no-else `if` in a bare While body tail, it
follows the actual AST let-body/block-let-tail ancestry and validates the
paired Never ValueId and checked unit/fill/read rows. Other conflicting
expression types still refuse. Three folded-order and five while-origin
negative controls refused.

**Actual integration, Switchblade v0.1.25**
(`2398cb866bc79787ecbebb255540b96c3591e1c4`), pinned Blood v0.0.28
(`c3b7430d145ebedb7248e0b92a86780d14c8c211`), Rust 1.100.1:

- Whole checked five-file Spring workspace, source digest
  `3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e`:
  81/81 declarations generated untouched Rust; 16 original Rust tests
  passed with 16 exact test-only allocation guards. After Matcher
  improvements, generated Rust is byte-identical to this guarded baseline
  (SHA-256 `11182edc38e1fd272cfee0506e72313b68e1085b112ac2c112a07840e099dd69`).
  Optimized production library also compiled, without undefined
  allocator/guard symbols. The native CLI emitted all source tests; test
  names were independently checked against the official Blood test list.
- Complete Matcher selection (two original files and automatically staged
  search dependencies), source digest
  `7dfc4faa52834eee2ddf01a08a91e616512e73a5895e80b3d1752b1043c56b17`:
  v2.2 batch semantic exporter, exact budget parser. Full audit reports
  32/33 supported, 20 test guards, and explicitly refuses
  `switchblade.match_class_is_contiguous`: its typed body exists but the
  reader does not include a checked body for it. The pinned
  `AccessUnit.Value` branch is the next candidate for retaining the
  solver's checked graph and facts; the actual tag for this target is
  not yet observed. This
  function is used by the full app; it is not treated as dead or marked
  checked. No full-scope Rust output is written on this refusal. Requesting
  the other 32 actual checked declaration roots generated untouched Rust
  (SHA-256 `ead451a1278249f059f9ae94024f15e2a75514b17bc5b5017058b2c9a449971f`),
  and optimized Rust executed all seven original compiler-checked tests,
  7/7 passed. Exact test IDs and 20 test-only allocation guard mappings
  were verified, with the unselected budgeted function explicitly outside
  this run's scope. This is not full Matcher conversion or proof that every
  guarded function was reached in these tests.

### Reproducing the guarded native path

Use the official pinned Blood and Rust toolchains. The independent parser
build script reconstructs a new compiler source tree from the exact pin,
verified full v2.1 patch (`af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56`),
`compiler/budget-wire-extension.patch`
(`f1361e8afac6fd56be2420093ad5dcbe5a68703150b69da8f79c2aa0361bd7bb`),
`compiler/native_surface.blood.in`, and `compiler/native_syntax_entry.blood.in`.
It checks exact source digests before building, keeps output outside the
original checkout, and optionally copies a dormant compatible cache rather
than touching a live compiler DB.

```sh
# $BLOOD_SRC: exact Blood Git checkout; $BLOOD: official Blood 0.0.28 binary.
# Run from Heme root; all output directories must be fresh.
bash scripts/blood2rs/native/compiler/build_syntax_reader_from_combined.sh \
  "$BLOOD" "$BLOOD_SRC" scripts/blood2rs/experimental/compiler-facts/compiler-v2.1.patch \
  /tmp/b2r-syntax-budget
(cd scripts/blood2rs/native && "$BLOOD" --db .blood/store build --offline --dev -o /tmp/b2r-native)
# First run the existing target.py --export-only --batch-reader with the
# exact v2.2 exporter and compiler-v2.2-batch.patch (see targets/README.md).
# Then, from the checked target export, generate and verify directly:
python3 scripts/blood2rs/target_native.py --export-run /tmp/b2r-checked-target \
  --native-emitter /tmp/b2r-native --syntax-reader /tmp/b2r-syntax-budget/blood-syntax \
  --compiler "$BLOOD" --out /tmp/b2r-native-result --verify
```

The wrapper uses Python only for staging, receipt validation, scaffolding
Cargo, and test orchestration; Rust text is emitted by the Blood-native CLI.
Full-scope refusal remains fail-closed; neither source nor generated Rust
is hand-edited.

The complete public target-native entry also passed the automated
Matcher test-root recipe (`targets/switchblade-matcher-test-root.json`):
selecting only the original `search/matcher_tests.blood` derives the
24 referenced declarations by official Blood checks, preserving
all seven original tests and 31 selected declarations across three
source files. v2.2 batch export used one invocation (106.046s).
The integrated `target_native.py --verify` command generated the
whole selected closure unchanged, Cargo-checked and executed all
seven original named tests in both languages and verified 20 exact
budget guards. It did not silently remove the unselected two unrelated
declarations from a whole-source request. Generated SHA-256
3908a510244558f40fc69d8330b8909bbc3191b90746a46f844f061d4ecde0ec.


### Verified additive ValueBody receipt gate and complete Matcher conversion

The actual experimental v2.3 producer preserves the complete Access solver
result for layout-erased ValueBody units, rather than promoting a typed-only
graph. Its scope is the verified pinned producer; not every unsupported
Access shape is promoted to a checked body. The native consumer accepts an optional
`value_checked_bodies` list only together with `access_body_kinds`;
complete actual `Value` (`identity_match=true`, `facts_complete=true`)
observations must match the marker set, one unique compiler `DefId` per
caller. Conflicting duplicate observations, missing tables, invalid
origins, incomplete Access facts, and contradictory unavailable states
refuse. Every unique marker must also match exactly one common
`checked_bodies` entry with loan/drop arrays and exact typed/checked
declaration anchors (same caller/file/body/kind/UTF-8 span). Markers alone
grant no checked status. Older reports without either table continue to
use the common checked-body table, so the earlier whole-Matcher refusal is
unchanged. Synthetic transport controls exercised valid marker, exact
duplicate observation and legacy common-body routes plus seventeen
inconsistent receipt variants; all three valid routes compiled actual
generated Rust and all seventeen invalid variants refused output. Existing actual reports regenerated 81/31 declaration
Spring/automatic Matcher test-root modules byte-identically and reproduced
the historical v2.2 complete-scope Matcher refusal byte-identically. None of
these synthetic validations establish an actual solver result.

**Actual whole Matcher v2.3 gate passed**: the official pinned compiler
reader was built with `compiler-v2.3-value.patch` SHA-256
`ef00861d9ff04fbd8d1a5fa7756e533d910eeffb7882779f3766e93142288d4d`;
semantic exporter binary SHA-256
`5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da`.
Actual three-file public target export, workspace SHA-256
`7dfc4faa52834eee2ddf01a08a91e616512e73a5895e80b3d1752b1043c56b17`,
now contains exact actual `AccessUnit.Value` receipt for
`switchblade.match_class_is_contiguous`, `DefId(7,22)`, correct identity
and complete Access facts, 10 checked expression rows and one checked
body declaration anchored at byte span 2876..3301. The earlier v2.2
report remains refused when reused; no typed-only fact was promoted.
The native converter's verified executable SHA-256
`3b5411a3651576738e44a6341e9d1c75631f8c7164f0b1898cab2d0f9472a738`
emitted **all 33/33** selected declarations, no diagnostics, from actual
reprojected compiler facts. `target_native.py --verify` successfully
compiled the untouched generated Rust and passed all **7/7 original
Rust tests and 7/7 official Blood tests**, exact canonical test identities
and **21/21** source budget guard identities. Generated Rust SHA-256
`d6bd37f15ad09d24cc77ac44dc43d2f49b045c6b5805e6052214c55fe6a98b7a`.

The original test suite did not directly call the newly supported helper.
The independent `tests/matcher_class_compare.sh` automatically enumerated
all 13 actual unit variants from the verified Surface enum, built a separate
pure official Blood stdout oracle (same original staged source bytes,
separate generated program root/package scaffold), and appended a generated
reference-test suffix only to a copy of the exact verified Rust module.
All **13/13** booleans matched exactly, and the optimized Rust test exercised
the actual zero-allocation guard for every variant. Both stdout SHA-256
`c2a3a85ee5020416e1b770892405f58e3aea3ac76a074250df16a0fa692722b5`.
This adds thirteen observations and one dedicated probe test, not thirteen
original tests; it does not claim all possible allocation behavior of every
other function or a universal semantic-equivalence proof.

For whole Matcher instead of the separate v2.2 automatic test-root slice,
use `targets/switchblade-matcher.json`, the exact compiled v2.3 exporter
and `experimental/compiler-facts/compiler-v2.3-value.patch` in the existing
`target.py --export-only --batch-reader` command, then the same budget
syntax reader and v23b native emitter with `target_native.py --verify`.
Use a fresh compiler database for v2.3: its private analysis packing is not
compatible with earlier reader DBs. The exhaustive helper probe accepts the
verified wrapper's `syntax/manifest.json`, `audit.json`, `crate/src/lib.rs`,
and pinned dev/unwind Heme runtime rlib root. If multiple unrelated build
variants exist, explicitly select the verified runtime with `B2R_RT_RLIB`.
The probe records the runtime SHA, original source and emitted module hashes;
it does not modify the checked export or generated crate.

The v2.3 Spring official target batch regression retained every old semantic
row and the full syntax JSON across five original files (one invocation,
120.492s). The public native wrapper emitted all 81/81 declarations,
checked Rust successfully, executed 16/16 original named tests in both
languages and verified 16/16 exact source allocation guards. Generated
Rust remained byte-identical to the prior guarded v22c result, SHA-256
11182edc38e1fd272cfee0506e72313b68e1085b112ac2c112a07840e099dd69.
The updated ordinary-Python default 277-scope proof belongs to its own
frozen snapshot; v2.3 does not claim a full 277 rerun at this later HEAD.

## Independent compiler Surface extensions

The original v23 budget-capable syntax build remains the default.
The new reviewed control and catalog projections are explicit source
extensions, with exact patch and post-application source hashes:

```sh
# From Heme's root with the exact pinned Blood checkout and binary:
B2R=scripts/blood2rs
BLOOD_SYNTAX_PROJECTION=control-v24 bash "$B2R/native/compiler/build_syntax_reader_from_combined.sh" \
  "$BLOOD_BIN" "$BLOOD_SRC" "$B2R/experimental/compiler-facts/compiler-v2.1.patch" \
  /new/isolated/control-reader
BLOOD_SYNTAX_PROJECTION=catalog-v25 bash "$B2R/native/compiler/build_syntax_reader_from_combined.sh" \
  "$BLOOD_BIN" "$BLOOD_SRC" "$B2R/experimental/compiler-facts/compiler-v2.1.patch" \
  /new/isolated/catalog-reader
```

The control revision projects actual try-result, try/catch, fail, closure
expression and callable type/failure-clause fields from the original
compiler's Surface arena, not reconstructed source syntax. The catalog
revision adds exact namespace, declaration and call-site spans from that
same arena, for the native staging workflow. The official compiler
builds of both variants and old/new row comparisons on the pinned
Color/Text and Calc checked exports succeeded. The latter nine-file
target includes four byte-preserving automatically masked files.
These parser results alone do not claim complete Rust emission or tests.
The ordinary checked semantic facts stay unmodified when the independent
parser is reprojected. Previously recognized old Surface rows are required
to retain every legacy field, not merely their positions.
