# Switchblade migration checkpoint

This file records concrete acceptance scopes, not a completion percentage.
Inputs for this checkpoint:

- Switchblade v0.1.25: 2398cb866bc79787ecbebb255540b96c3591e1c4.
- Official Blood v0.0.28 source: c3b7430d145ebedb7248e0b92a86780d14c8c211.
- Heme base: fd05e41bdad5f2112e13651adfcee50a6d09eab919c69e9c8dce1d3dc0520788.

## Actual checked slices and packages

The external-target CLI keeps root files intact, adds declarations only
through the pinned checker, and refuses nonempty generation/omission
diagnostics. Test verification checks the original named Blood test
results and the corresponding generated Rust tests, rather than only the
aggregate count.

| Scope | Selected source files | Automatically added declarations | Blood native tests | Unedited Rust tests |
|---|---:|---:|---:|---:|
| Matcher | 3 | 3 | 7/7 | 7/7 |
| Color and text | 5 | 0 | 20/20 | 20/20 |
| Calc with date/time and locale | 9 | 133 | 24/24 | 24/24 |
| Spring/motion | 5 | 0 | 16/16 | 16/16 |
| ui_handoff whole package | all 3 source files | original package | 15/15 | 15/15 |
| ui_render_plan whole package | all 3 source files | original package | 15/15 | 15/15 |
| ui_doc whole package | all 3 source files | original package | 18/18 | 18/18 |
| plugin whole package | all 11 source files | original package | 16/16 | 16/16 |
| ui_authority whole package | entire original package | original package | 21/21 | 21/21 |
| bwasm whole package (release) | 21 | original package | 14/14 | 14/14 |
| Datetime deterministic-clock subset | 16 | 19 | 36/36 | 36/36 |
| Mixed pure conversion tests | 26 | 86 | 52/52 | 52/52 |

254 paired executions in these 12 independent target runs, 253 distinct
original tests (one shared input-text test runs in both color and calc).
The mixed conversion scope selects 31 of 32 source tests from
convert_tests.blood plus 21 other original tests; the 1 application-Host
test is explicitly unselected, not skipped or passed. These are selected pure
features/dependency packages, not the full desktop application. The
Rust runtime's added public ASCII and strict percent decoder tests also
passed five; the tests cover the 256 byte inputs, Unicode and failure
offsets, transactional append behavior, and exact std.enc lowercase hex.

The exact original workspace also passed the official offline frozen
package check: 1,586 pinned tracked files; both locked external packages
resolved; all 16 workspace packages, including the 15 in the entry DAG,
and 20,576 checked definitions returned zero diagnostics. This validates
the Blood input workspace, not the generated Rust app.

The pure graph driver verified **plugin.host**, including bwasm and
plugin in declared order, using exact pinned source/manifest blobs and
the original package manifests. The actual `--verify --release` run
generated 47 Rust files from 41 Blood source files, passed Cargo check
for all three crates, and matched all 54 original tests (bwasm 14,
plugin 16, plugin.host 24) in both languages. No host process or GUI
was started. Including this graph, the 12 scopes plus graph collectively
record 308 paired test executions, 277 distinct original tests
(31 overlaps by original identity), 95 original file paths (82
whole, 13 partly selected). The old pre-hex runtime graph compile
failure and bwasm dev failure are retained as separate outcomes. The complete bwasm package
(21 source files) now generates with no diagnostics, passes Cargo check
(all targets), and a fresh strict target CLI --verify --release matched
all 14 original named Blood/Rust tests. The original
dev Blood run had two SIGSEGV results (12/14 pass); that dev result is
not replaced or excused by the release pass.

The pre-existing Heme ANSI generator was regenerated without facts on
both sides of the migration: three raw Rust files and four metadata files
were byte-identical and both ran with zero messages. This is a particular
legacy regression, not an all-Heme reproducibility claim.

## Inventory of the regular entry

The original entry is switchblade.main in src/main.blood. It opens
stdlib Host/Argv/Libc/PoolTasks and provides ui.WindowHost,
switchblade_host.DesktopHost, DarwinIoPolicy and the AppLive bundle
before app_main. AppLive contains 22 declared layers. These are host
interfaces, not test inputs; the inventory does not execute them.

The pinned workspace's declared entry closure contains 13 local and
two locked packages. The static AST inventory identified:

- 914 relevant source files parsed statically; one compiler-template
  source remains an explicit conversion gate. Static parsing is not
  compiler expansion or successful translation.
- 23 C ABI-derive sites (11 also request Metal); three user-defined
  deriver declarations are preserved rather than interpreted by the
  converter.
- Six extern-service declarations with 245 declared operations when
  including test files. The four declarations outside test files
  contain 242 operations: WindowHost 49, DesktopHost 190,
  MacUnsafeHost 1, DarwinIoPolicy 2.
- 178 native source files in the reachable ui/switchblade_host
  packages (33 and 145 respectively). These native implementations
  are not Blood source to be translated by blood2rs.
- Six potential legacy flatten-name collisions in ui: Ink, Tape,
  TapeRun, field_delete, moving and put. A namespace-aware emitter
  must preserve their compiler-resolved identities; do not manually
  rewrite individual generated names.

## Host ABI declaration-only check

On x86_64 Linux, a separate declaration-only layout gate checked **22
of 23** reachable C ABI derive declarations against the original
tracked C headers. Clang 19.1.7 and rustc 1.100.1 both accepted the
generated compile-time assertions: size, alignment, every struct field
offset, and unit enum discriminants. Explicitly aligned bit-storage
wrappers model SIMD field memory layouts, not callable Rust SIMD ABI.
`ui.Capabilities` remains an explicit unsupported row: the header
returns its flags as `uint64_t`, not a matching asserted C struct.
The CLI deliberately exits nonzero for that uncovered type even though
the other 22 contracts passed. Neither compiler linked or executed
any host implementation. This is not an expansion of custom derivers,
a verification of Swift/Metal/call ABI, or a generated host adapter.

```sh
python3 scripts/blood2rs/abi_layout.py --source /path/to/switchblade \
  --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 \
  --entry-package switchblade \
  --header libs/ui/mac/ui_types.h --header libs/ui/ui_host_abi.h \
  --header libs/switchblade_host/mac/switchblade_abi.h \
  --out /new/layout-evidence
```

See the per-type receipt, generated assertions, and compiler exit codes.

The next static gate verified **239 C prototypes** from the 242
production extern-service operations. It projects the pinned compiler's
reviewed scalar/slice rules (slice becomes pointer + size_t, mut slice
uses a writable pointer) and uses only the layout-verified nominal
types. The callback marker `ui.LiveEventCAbi` was resolved from its
actual `@c_symbol` provider to its unique `@c_fn` declaration; the
callback type matched the C `poll_live` parameter. That is a
callback signature check, not a provider address/link/call check. The
two DarwinIoPolicy libc operations have no declarations in the selected
tracked headers (a macOS SDK is needed), and remain explicit failures.
The Clang translation unit containing the 239 prototype assertions
compiled with exit 0. An independently changed width in the real
`blood_ui_set_logical_size` assertion failed Clang as expected.

The same 239 verified prototypes and layout records automatically
generated a separate Rust raw declaration module. Official Rust 1.100.1
accepted its metadata with improper_ctypes and
improper_ctypes_definitions denied. These are `unsafe extern`
declarations only, with no call sites, linker inputs, or host execution.
Their safe lifetime/ownership/capability wrappers and platform build
integration are still required. The two unavailable SDK declarations
keep the overall tool's exit nonzero even though the checked C and Rust
translation units compile.

```sh
python3 scripts/blood2rs/abi_contract.py --source /path/to/switchblade \
  --revision 2398cb866bc79787ecbebb255540b96c3591e1c4 \
  --entry-package switchblade --layout-receipt /new/layout-evidence/receipt.json \
  --header libs/ui/mac/ui_types.h --header libs/ui/ui_host_abi.h \
  --header libs/ui/mac/ui_abi.h --header libs/switchblade_host/mac/switchblade_abi.h \
  --rustc "$(command -v rustc)" --out /new/prototype-evidence
```

## Next acceptance gates

1. Continue topological pure packages (bwasm, plugin.host); a clean compilation is a separate gate before
   testing. Namespace resolution uses the longest declared package
   prefix, so plugin.host and plugin cannot be conflated.
2. Use checked expression values, resolved callees/traits, intrinsics
   and access evidence rather than flattening distinct namespace
   identities or guessing ownership. Batch checked graph extraction
   and cache by the exact workspace digest for scale.
3. Require official compiler expansion for ABI declarations and verify
   the generated host layout/bindings against their C/Metal/Swift
   contracts. The existing native host implementations must be
   linked through reviewed Rust adapters with explicit capability
   boundaries; do not attempt to run the desktop host as a test.
4. Only after package/ABI/runtime gates, translate the actual entry
   and check the real app build and appropriate platform tests. A
   successful original Blood workspace check still does not prove
   its Rust counterpart.

## Actual compiler-driven Rust

The selfbuilt schema-2 reader exported 8,675 semantic records from the
original Spring production and test files, preserving all 177 legacy
direct calls. The independent Python-parser crosswalk located 2,445
distinct caller/ranges (2,421 original and 24 compiler continuation
blocks), 2,415 with authoritative expression types. The 30 other ranges
are short-circuit/pattern conditions; they are not invented as values.

With those two actual reports from the exact five-file Spring workspace,
the Python emitter produced zero messages or omissions; it consumed
1,697 scalar sites, 74 resolved call routes, 68 ownership guards and
six reviewed sqrt intrinsic sites. The six emitted sqrt expressions are
the only generated Rust body changes against the earlier source-only
result. All six generated Rust files were byte-identical when the
strict provenance check was enabled, and all 16 original tests passed
against the generated crate. 61 observed intrinsic sites remain
unlowered by the new checked-intrinsic rules, and use the ordinary
emitter or retain its diagnostics.

The independently compiled Blood-native emitter used the actual checked
manifest to generate 9 real Segment declarations and compare 27 bitwise
observations with the original official Blood program. A second slice
of the original Spring test helper source generated 6 declarations and
compared 23 more observations (including numerical integration). Both
generated programs were compiled by the official Rust toolchain without
editing the converted declarations. These 50 observations are separate
from the original named-test counts; they do not prove all inputs.

The actual public `target.py --reuse-export --verify` path was then
run with all five reports and strict source provenance. The 11,065
semantic/CFG records retained 227 direct calls. It checked the same
source workspace and verified the exact compiler image and patch,
consumed 2,115 scalar sites, 82 resolved call routes, 76 ownership
guards and six sqrt intrinsics, and generated the same six Rust files
byte-for-byte as the two-report result. Cargo check (all targets) and
both native-language test runs succeeded, with all 16 test identities
matched and no failures or omissions. There were 79 observed intrinsic
sites; 73 were not lowered by the new checked-intrinsic rules. The
actual-output negative controls independently refused stale staged
dependencies, changed report bytes, and a deliberately contradictory
f32_sqrt argument with recomputed cache hashes, each with exit 1 and
zero generated Rust files.

From the complete five-file Spring manifest, the Blood-native emitter
also compiled a 19-declaration independently buildable closure and
matched 62 exact observations (including the earlier 50). Auditing all
81 parsed declarations instead produced 50 *local* emissions and 31
explicit refusals; those 50 are not 50 independently compilable
declarations. The principal refusals were test declarations, unsupported
Surface nodes, missing exact Show/math mappings and a qualified value.
Neither this audit nor the selected closure constitutes a complete
native translation.

The subsequent runtime-aware native emitter uses pinned Heme
math/runtime adapters for compiler-resolved std.f32 operations and
derived Show, Hash and IEEE PartialEq. Its actual full Spring audit
reported 57 local emissions and 24 refusals (8 old-reader Surface
loop/recur cases and 16 test declarations). A separately closed
55-declaration subset compiled with the official Rust toolchain,
and all 2,050 reference output rows matched the original official
Blood execution, including an 1,800-step bitwise pose trajectory,
the original pose hash, finite/NaN/infinite/signed-zero edge cases,
Show/Hash, presets, retarget and advance. The pinned runtime is an
explicit generated dependency, not libm/Debug substitution. These
reference rows overlap earlier 62 observations; they are not
additional application-completion counts.

These are retained earlier measurements. The verified v2.1 update now
projects all 39 original short-circuit and pattern branch receipts
across all five Spring files and all 99 previously unsupported Surface
expression IDs, with zero unsupported expressions there. All six prior
semantic tables compare equal across the independently read five files.
The 11,065 existing expression records and 227 direct calls are
unchanged. A fresh official stage, trusted detached report import and
strict target.py reuse consume all 39 branch sites, with zero ambiguity,
16/16 matching original Blood/Rust tests, and the same seven generated
Rust files byte-for-byte as the v2 result.

In the Blood-native path, the verified v2.1 parser projection first
allowed all 65 non-test declarations to compile together; 2,268 actual
reference rows matched the original Blood byte-for-byte (including the
previous 2,050). An independent compiler parser build then projected
the 16 real original test declarations. All **81/81** declarations
generate together (no diagnostics) with the native emitter v20; the
complete `target_native.py --verify` workflow passed Cargo check,
all 16 exact original Rust test identities, and the original Blood
native run 16/16. No generated Rust source was edited. These are the
same 16 Spring tests, not an extra 16 unique application tests. The
two original zero-allocation function budgets are enforced by the
Python test path but not yet by the native emitter; its test pass
is a functional result, not a resource-budget claim.

The first actual UI naming collision is also checked end to end:
ui.Ink and ui.slab.Ink retain distinct Rust aliases, while both original
derived Show labels remain Ink. A declaration-only closure automatically
included ui.Tok, and an independent stdout-only oracle compared 19
original Blood/Rust observations (variants, fields, Hash/Show/Eq, signed
zero, nonfinite and decimal tie floats) byte-for-byte. The generated
Rust body is unchanged by the oracle harness. The other five flatten
collision groups and generic/dynamic owner resolution remain open.
Use the pinned `switchblade-ink-collision.json` target and
`tests/ink_collision_compare.py` with a fresh output directory.

The complete application remains a distinct acceptance level: whole
UI/global package namespaces and generic/trait/ownership coverage,
compiler expansion of custom derivers, native host adapters with
reviewed ABI/lifetimes, external dependencies and real entry linking
must all be resolved. No host entry was executed.


The isolated v2.2 reader has also been selfbuilt from the exact pinned
Blood compiler. One actual batch over all five original Spring source
files completed in 122.67 seconds with one reader invocation (the
previous per-file workflow used a separate semantic and syntax
invocation for each file). All seven raw semantic tables, record
multiplicities and complete syntax structures matched the independent
verified v2.1 outputs; old single-file commands were also rerun
successfully. This is not a cross-environment speed ratio or a
whole-workspace capacity guarantee. The normal target CLI now accepts
`--batch-reader`, using the same complete checked-export gate.

An independent actual canonical binding replay verifies 176/176
plan-local typed calls on these original five files; 51 outside-plan
and 76 unsupported callee kinds are not selected by guessing. The
new source-anchor-backed emitter route is opt-in and its full paired
test run is a separate acceptance gate.
