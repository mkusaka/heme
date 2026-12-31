# Native paired test execution

This command is an **actual test run** after already successful
native `--translate` and `--cargo-check` commands. It differs from
`--verify-paired` (read-only validation of recorded results). No Python is
needed by either native command. The native executable was officially
typechecked and built; read-only archived receipt validation and new test
execution are deliberately separate evidence.

```sh
"$STAGE" --test-paired \
  "$DIRECT/receipt.json" "$DIRECT_RECEIPT_SHA256" \
  "$CARGO_CHECK/receipt.json" "$CARGO_RECEIPT_SHA256" \
  "$HEME" "$GIT" "$GIT_SHA256" "$BLOOD_BIN" "$BLOOD_SHA256" \
  "$CARGO" "$CARGO_SHA256" "$RUSTC" "$RUSTC_SHA256" \
  "$CLANG" "$CLANG_SHA256" "$MOLD" "$MOLD_SHA256" \
  "$TRUSTED_OFFLINE_CARGO_HOME" "$NEW_TEST_OUTPUT"
```

Use trusted locally produced receipts from the selected reviewed pipeline,
not arbitrary third-party JSON, Rust source, compiler binary, or Cargo
cache. Paths are absolute canonical paths with no symlink ancestors. All
output directories are fresh and outside prior conversion/check/runtime/
toolchain/cache inputs. The current native Cargo check is pinned to **dev**;
release evidence is not admitted. The toolchain and runtime are pinned to
the same exact official Blood 0.0.28 and Rust 1.100.1 binaries and runtime
identities as the existing `--cargo-check` implementation. Explicit
reviewed Clang 19.1.7 and mold 2.37.1 executables are SHA-pinned and
version-probed; their pre/post hashes are in the execution evidence.
The child PATH is assembled only from these specific tool directories
and the stock system directories, not ambient PATH. Upstream
`BLOOD_CC` selects the absolute Clang executable; `BLOOD_DEV_CC=clang`
and `BLOOD_TEST_CC=clang` select the checked backend mode. `CC` is
explicit; `BLOOD_USE_MOLD=1` requests mold only for eligible native
links (not a guarantee every link uses mold). Rust Cargo command
arguments/lock remain unchanged. No ambient `LD_LIBRARY_PATH` is
inherited; the existing pinned Rust toolchain library path is retained.
The official installed sibling `std-store`, local Rust toolchain support files and
explicit prepared offline Cargo cache are trusted local dependencies;
this is not an OS isolation/security sandbox. Cargo config overrides in
cache/ancestor directories are refused. The cache may receive Cargo's
ordinary cache-lock bookkeeping; original manifests, source, lock,
generated Rust and prior evidence are re-read but never rewritten.

The source preflight verifies the actual pinned conversion, original
catalog, coordinate-preserving selected declaration masks, stage check
rounds and final source identity, full projected workspace, original
capability-free leaf manifest, actual parser/semantic producer identities,
complete authored roots/checked tests, generated Rust IDs and test budget
identities. It refuses declared capability needs, unsupported executable
leaf declaration kinds, direct host/capability namespace references and
external bindings. No GUI, service provider, native/FFI archive,
application entry point or arbitrary package command is run. A pure local
package with selected tests only is required. These scope checks are not
a proof of arbitrary generated code safety.

The prior native Cargo receipt is pinned to the same conversion and
runtime; successful Cargo exits and raw captures, generated library,
manifest, lock, metadata and independent lock-provenance proof are
revalidated. Only the three exact generated crate files are copied; the
new location receives independent `cargo metadata --offline --locked
--format-version 1` and equivalent lock proof before any tests.
The separate original oracle copies only the exact selected **checked
masks**, literal package manifest and checked pre-stdlib workspace,
not the original whole repository or std test sources. Source identities
are compared before and after execution.

Fixed execution commands:

- Original official Blood: `test --offline --engine native --json
  --no-color --db <fresh oracle-db>` with `BLOOD_NO_VERDICT_CACHE=1`,
  fixed allowlisted environment, fresh DB/cache and explicit compiler
  digest. Its actual result must match all original test names and source
  paths, with native engine, uncached pure direct tests, one case and
  complete observations, before any generated Rust tests execute.
- Rust: `cargo test --offline --locked --lib -- --list`; exact Rust
  identity set must match the original checked source tests before running
  `cargo test --offline --locked --lib -- --format pretty --color never
  --test-threads=1`.
- Actual fresh logs are fed to the existing independent
  `verify_paired_tests(PairedTestInput)` in the same Blood program.
  Its nested receipt retains `execution_performed:false,replay_only:true`
  because validation itself does not execute anything. The enclosing
  **execution** receipt records `status:"tested"`,
  `execution_performed:true,replay_only:false`, actual command receipts,
  exact matched pass counts, original identities and budget-guard
  validation hash. It does not assert production equivalence or complete
  Switchblade conversion.

Each actual subprocess uses a fixed argument vector (not shell source),
allowlisted environment, bounded output and its pinned executable.
`*.request.json` is saved before invocation; `*.stdout`, `*.stderr`,
`*.exit` and `*.command.json` preserve observed captures, exit/signal,
timeout/truncation/spawn flags, argv/cwd/identity and environment digest.
A refusal, missing result, nonzero exit, partial/extra/ignored/cached
test, or changed identity cannot produce a final success receipt.
An incomplete marker or captured failure remains evidence. The outer
worker should impose address-space/time/disk limits. The native runner
leaves subprocess groups inherited so the existing worker group guard
can stop descendants; it does not create independent timeout groups.

## One shell-only sequence for the four established scopes

```sh
"$HEME/scripts/blood2rs/native/stage/run_native_verified_four.sh" \
 "$RUN/four-new" "$HEME" "$SWITCHBLADE" "$BLOOD_SRC" "$BLOOD_BIN" \
 "$GIT" "$SYNTAX" "$READER" "$NATIVE" "$STAGE" "$STAGE_SHA256" \
 "$CARGO" "$RUSTC" "$CLANG" "$MOLD" "$TRUSTED_OFFLINE_CARGO_HOME" spring matcher color calc
```

`STAGE` must be a newly verified combined executable containing all three
routes; do not substitute the older conversion-only ELF. The wrapper
reuses the unchanged `run_native_four.sh`, then the native Cargo check
and paired test route sequentially for each scope. Separate new
`conversion`, `cargo`, and `tests` roots preserve each distinct gate.
`verified.tsv` gets a row only after all three actual stage commands
exit successfully and their receipt hashes are present. Native raw logs
and histories remain independently inspectable. The wrapper has the
same optional shell-only AS/memory/disk resource-stop settings and does
not parse or synthesize success claims with Python/JQ. The four names are
a convenience for this existing verified fixture set; the native API
uses the target catalog and source identities, not per-function rules.

## Pinned executable identities (Linux x86_64)

| Executable | Reviewed SHA-256 |
|---|---|
| Combined Stage | `77774b1d10d6a6777637dccf5118c0d9838d4a51c66edf5e75e491042d978032` |
| Official Blood 0.0.28 | `988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10` |
| Cargo 1.100.1 | `f5feea24962b670205ff7e8d9d465e4a2444f8e5b741beb063d3060d09c40f7f` |
| rustc 1.100.1 | `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df` |
| Clang 19.1.7 | `0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a` |
| mold 2.37.1 | `1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192` |

See [the setup and normal workflow](DIRECT_CONVERSION.md) for the original
source revisions and semantic/syntax/emitter identities. Build the new
combined Stage from the repository, not from a historical conversion-only
source checkout.

A separately pinned `--cargo-check` invocation accepts the new direct
receipt, the current reviewed Heme runtime and explicit Cargo/rustc
executables plus digests, trusted offline Cargo home and fresh output. It
runs locked metadata resolution and Cargo all-target check only; the
result says `rust_checked:true, tests_executed:false, host_executed:false`.
The `--cargo-lock-provenance` command can independently revalidate a
recorded lock and metadata:

```sh
"$STAGE" --cargo-lock-provenance "$BASE_LOCK" "$BASE_SHA" \
 "$ACTUAL_LOCK" "$ACTUAL_SHA" "$METADATA_JSON" "$METADATA_SHA" \
 "$CRATE" "$HEME" "$NEW_PROOF"
```

The native lock parser checks the exact root and external versions,
registry checksum/source, immutable Git revision where applicable,
local package identities/manifests/paths and dependency/metadata graph
against the trusted root lock. Unknown or inconsistent rows refuse.
It does not run Cargo. The actual combined Cargo gate independently
captures the new Cargo result and validates this proof.

## Actual final combined execution

The same reviewed Stage ELF above successfully ran all four original
scopes through `run_native_verified_four.sh`, generating exact prior
v24 Rust bytes and creating fresh Cargo and both-language test receipts.

| Scope | Emitted declarations | Fresh stage checks | Original Blood / Rust passes | Allocation guards |
|---|---:|---:|---:|---:|
| Spring | 81 | 1 | 16 / 16 | 16 |
| Matcher | 33 | 2 | 7 / 7 | 21 |
| Color/Text | 108 | 1 | 20 / 20 | 10 |
| Calc | 247 | 27 | 24 / 24 | 35 |
| Total scope executions | 469 | 31 | 67 / 67 | 82 |

Every original Blood test was newly executed by the native engine
(cache hits 0), every expected Rust test passed, and every source
allocation-guard identity matched. See the [full exact pin and result
table](DIRECT_CONVERSION.md#actual-combined-four-scope-result). These
are the existing verified scopes, not a full app port or new unique
coverage. The independent read-only receipt replay is separate.
