# Direct immutable text constant — observed v5-r2 reproduction notes

## Scope and verified result

This is one additional direct native Blood→Rust emitter rule on Switchblade v0.1.25
(commit `2398cb866bc79787ecbebb255540b96c3591e1c4`), not a port of the
application's argument parser or the whole CLI. The original source declaration
`switchblade.CLI_USAGE` in `src/cli_args.blood` is one exact immutable
string literal. An independent compiler/Surface/source proof established the
original bytes before Rust generation. The narrow emitter requires the
physical same-file declaration span, unique compatible Const Contract, exact
DefId, the one matching `solved_concrete` Access observation with
`identity_match=true` and `facts_complete=true`, exact typed and checked
body/literal and ownership/place evidence, and the decoded original literal
bytes. It refuses unsupported text constant references, arbitrary runtime
borrowing/ownership, and non-proven computed values.

Actual official Blood0.0.28 source check: 403 definitions, zero diagnostics;
actual dev native emitter build exit0. On the selected one declaration,
the independently extracted original literal is 8,022 UTF-8 bytes (8,017
Unicode scalars). Generated `pub const CLI_USAGE: &'static str` was compiled
as a Rust library. A separate isolated Rust test compared
`CLI_USAGE.as_bytes()` against the original source-derived bytes: 1/1 passed.
Six previous separately verified generated subsets retained their exact
Rust bytes. This is not a new runtime test of those subsets.

**Failure history matters:** the first v5 emitter actually accepted the
incomplete-Access negative despite `facts_complete=false`, producing Rust
with exit 0. Retain this false acceptance, not a claimed rejection. Its
mutated fact SHA256 was
`1b691f42c0858938845ef86bc54a31285f9615d4d573570f4617503116bb3320`.
The corrected v5-r2 actual run used the exact same mutated data, refused
normally with exit1 and no Rust output. All 16 actual mutated metadata
controls refused without normal Rust output, signals, or resource guards.
No original Switchblade application, host service or OS CLI was launched.
The isolated generated-constant Rust equality test did execute.

See `v5-r2-static-text-literal-public-observed.json` for exact source,
build, independent proof, output and refusal SHA256s. The following
instructions describe the actual commands/constraints used; the portable
assembly as a fresh end-to-end run is not independently verified here.

## 1. Reconstruct exact candidate

Use the existing native v26 emitter snapshot preparation workflow with its
pinned source manifest. In a fresh isolated private directory, verify all
seven exact files against the `preimage_sha256` map from
`static-text-constant-v5-r2-source-manifest.json`, apply the
**cumulative** patch `static-text-constant-v5-r2.patch`,
and verify every authored file against the seven-entry postimage map before
any check/build. Do not apply the cumulative patch on top of v5.

- Candidate patch SHA256: `017b0a67b0a207939981a326855183f39e89aa76c866e54ca4d7ddea4e13c115`.
- Source manifest SHA256: `13b7352991aad3f3f7ec9cd3fab01e7c0d956c1e8634c89035a48c12b5d197ae`.
- Blood official v0.0.28 commit `c3b7430d145ebedb7248e0b92a86780d14c8c211`,
  Linux stock emitter SHA256 `988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10`.
- Clang 19.1.7 `0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a`,
  LLVM 19.1 `3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a`,
  mold `1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192`,
  Rust compiler `4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df`.

Use a private copy of the pinned stock std-store (actual 41 files), private
HOME/cache/package cache/tmp, no network and no external working tree
updates. Pin the compiler, std-store bytes, source files and all tool
binaries before and after. In the isolated seven-file project (its own
empty local Git root), run the stock official commands:

```sh
"$STOCK_BLOOD" load --stage-only --db "$CHECK_DB" .
"$STOCK_BLOOD" check --offline --json --all-errors --db "$CHECK_DB"
"$STOCK_BLOOD" build --offline --dev --db "$BUILD_DB" \
  -o "$EMITTER" heme_b2r_native.main
```

The exact actual environment used `BLOOD_OFFLINE=1`,
`BLOOD_TOOLCHAIN=local`, `BLOOD_TOOLCHAIN_AUTO=0`, J1, threads1,
query cache128MiB, explicit Clang/mold, private std-store and
`BLOOD_USE_MOLD=1`. Fresh check and build DB paths are distinct. The
actual run guarded 1,638MiB address space, starting free RAM≥6,656MiB,
disk≥6,144MiB, stopping free RAM<5,632MiB/disk<5,120MiB; timeout load/check
180s and build120s. Preserve refusal if the resources or tool/source pins
differ. No guard relaxation.

## 2. Obtain actual compiler data and generate

Use the existing pinned R3b semantic reader and V26 parser projection on
the exact original Switchblade static workspace, with source/lock/package
provenance. Their verified exporter hashes for this selected proof are
`164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af`
and `bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b`
respectively. Independently verify the real source/Surface/typed/checked
scalar Const evidence and exact source-span token before constructing the
manifest. The actual selected manifest contains just `src/cli_args.blood`
with source, syntax, facts and their exact hash pins under the verified
workspace digest. Do not manufacture facts from a desired Rust constant.

Run the newly built native emitter for one root only:

```sh
"$EMITTER" --audit "$MANIFEST" "$AUDIT" switchblade.CLI_USAGE
"$EMITTER" --manifest "$MANIFEST" "$GENERATED" switchblade.CLI_USAGE
```

Require normal exit0, no diagnostics, selected and emitted exactly
`switchblade.CLI_USAGE`, and an actual generated Rust file. Verify byte
parity of the previous six scopes via their original manifests and previously
accepted generated files, not substitute Rust examples. The actual audit/
generation children were guarded at 1,024MiB AS/90s (previous six scopes
120s), same memory/disk floors as above.

## 3. Isolated exact-byte Rust test and refusal controls

The independent byte oracle is the literal token from the exact original
source span, verified by the independent source proof. In this one known
case the original token is quoted UTF-8 with no escape/interpolation/internal
quote; remove the two quote bytes only, check decoded SHA256
`9da18b654f72f256528eae6b431e51cdae66f397510a6453d882b8050af29b47`
and length8,022. Do not decode arbitrary strings with this shortcut.
Write this actual derived oracle as a separate `expected.txt`. Compile
generated Rust as a library, then compile a **separate** test using the
pinned Rust compiler, Clang and mold:

```rust
#![forbid(unsafe_code)]
#[test]
fn original_usage_bytes() {
    assert_eq!(cli_usage::CLI_USAGE.as_bytes(), include_bytes!("expected.txt"));
}
```

```sh
"$RUSTC" --edition=2024 --crate-type=lib --crate-name cli_usage \
  --color=never "$GENERATED" -o "$LIB"
"$RUSTC" --edition=2024 --test --color=never --extern "cli_usage=$LIB" \
  "$HARNESS" -C "linker=$CLANG19" -C "link-arg=-fuse-ld=$MOLD" -o "$TEST_EXE"
"$TEST_EXE" --exact original_usage_bytes --nocapture
```

Check actual 1/1 test pass and unchanged generated/oracle/harness/tool
hashes. No native analyzed application test is run.

For negative controls, copy the exact same verified data into a new private
fixture per mutation, with its expected raw fact SHA and a new manifest
pin. The observed controls cover wrong typed text, both literal texts
contradicting source, missing/duplicate checked text, wrong ExprId,
incomplete/identity/DefId/kind/duplicate/missing Access, duplicate checked
body, wrong checked declaration op count, wrong Contract DefId, missing
checked ownership body and incomplete checked place graph. Run only the
selected constant emission against each separate mutated fixture. Expect
normal nonzero exit, nonempty diagnostics and absent output Rust, not a
signal/time guard. Preserve the original v5 false acceptance and the
corrected v5-r2 actual refusal on the exact same bad data in the evidence.
A positive wrapper result alone is not proof of a general Rust lifetime or
ownership conversion rule.
