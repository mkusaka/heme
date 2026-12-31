# Direct native Blood-to-Rust conversion and verification (v24-compatible)

This route supplements, never replaces, the evidence and source of the
frozen verified v24 converter. Its conversion-only path does not invoke
Python, Cargo, rustc, or the original application. It runs the actual
pinned Git snapshot, Surface reader, official offline Blood checker,
one actual semantic JSONL batch, independent actual Surface reprojection
and the Blood-native emitter. The combined Stage executable also provides
separate native locked Cargo verification and actual paired original/Rust
tests. The historical Python verification and older converter paths remain
available for comparison. No original source is edited.

## Exact base and producers

Use a current Heme checkout containing the combined Stage source (including
`cargo_pipeline.blood` and `native_test_run.blood`). Do not reapply historical
delivery ZIP patches. The previous conversion-only source is frozen at Heme
commit `53d126891fa6d0721f8ddb48db61da9212bc3a7d4663702e68d4cb5fdb6f21f5`,
with its subsequent tested runtime correction at
`94bc6dc2851cdae7b872ab6dfe386893924426afa8fdb6a6c780b23afa02e192`.
Those commits do not contain the new combined verification commands below.
Heme itself is not a substitute for the exact pinned external source.

The runtime used by the combined verification is identical to Heme main
`efdab242db13cfd79eba62ea9e5a842623acd2771a5a1b05b8b303043256e292`:
the five runtime crates, root Cargo.toml and Cargo.lock have canonical
source SHA-256
`8ca66e6cbd03b9b89888f2d336ea4f405c47501a55eba11be07362236aed57aa`,
and the root lock SHA-256 is
`f85324b887584fc598dbcc410e9940450d3419cdcadd763b2102219799199aae`.
The native verifier recomputes these identities.

The tested environment is Linux x86_64, official Blood 0.0.28,
Git 2.56.1, Clang 19.1.7 and mold 2.37.1. Rust/Cargo 1.100.1 was used for the prior
v24 and combined dev-profile verification, not for direct generation.
Prepare the committed
upstream sources and the official Linux x86_64 Blood distribution
from [the v0.0.28 release](https://github.com/anomalyco/blood/releases/tag/v0.0.28)
with its adjacent `std-store/`. Its archive SHA-256 is
`6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b`,
and the executable SHA-256 is
`988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10`.

From a fresh checkout (skip clones you have already verified):

```sh
git clone --branch main https://github.com/mkusaka/heme.git heme
git -C heme rev-parse HEAD  # record the reviewed combined-source revision
git clone --no-checkout https://github.com/anomalyco/blood.git blood-src
git -C blood-src checkout --detach c3b7430d145ebedb7248e0b92a86780d14c8c211
git clone --no-checkout https://github.com/anomalyco/switchblade.git switchblade
git -C switchblade checkout --detach 2398cb866bc79787ecbebb255540b96c3591e1c4

HEME="$(realpath heme)"
B2R="$HEME/scripts/blood2rs"
BLOOD_SRC="$(realpath blood-src)"
SWITCHBLADE="$(realpath switchblade)"
BLOOD_BIN=/absolute/path/to/official/toolchain/blood
GIT_BIN="$(realpath "$(command -v git)")"
printf '%s  %s\n' 988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10 "$BLOOD_BIN" | sha256sum -c -
export PATH="$(dirname "$BLOOD_BIN"):$PATH"
export BLOOD_STD_STORE="$(dirname "$BLOOD_BIN")/std-store"
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=128
# Point these at the actual installed executables, not toolchain-manager shims.
CLANG=/absolute/path/to/clang-19.1.7
MOLD=/absolute/path/to/mold-2.37.1
export PATH="$(dirname "$CLANG"):$(dirname "$MOLD"):$PATH"
export CC="$CLANG"  # producer-build toolchain; paired execution sets its own pinned environment
TOOLS="$(mktemp -d)"
RESULTS="$(mktemp -d)"
```

Use exact semantic v2.3, catalog Surface v25, and the v24 Calc-complete
emitter. The following repository recipes prepare them in new independent
directories. This **one-time build** uses Python in the reader setup;
it may require several GiB of memory and disk. Do not reuse an older
semantic query database. See [producer details](../README.md) and
[compiler facts](../../experimental/compiler-facts/README.md). The
verified binaries from an earlier matching build can be used instead.
A different compiler/linker/platform may produce different ELF bytes:
the direct runner refuses an unreviewed digest rather than accepting it.

```sh
F="$B2R/experimental/compiler-facts"
bash "$F/build-reader-v2.sh" "$BLOOD_SRC" "$TOOLS/reader" "$F/compiler-v2.3-value.patch"
READER="$TOOLS/reader/blood-facts-v2"
BLOOD_SYNTAX_PROJECTION=catalog-v25 bash "$B2R/native/compiler/build_syntax_reader_from_combined.sh" \
 "$BLOOD_BIN" "$BLOOD_SRC" "$F/compiler-v2.1.patch" "$TOOLS/syntax-reader"
SYNTAX="$TOOLS/syntax-reader/blood-syntax"

mkdir "$TOOLS/emitter-src" "$TOOLS/emitter-bin"
cp "$B2R/native/"*.blood "$TOOLS/emitter-src/"
NATIVE="$TOOLS/emitter-bin/blood2rs-native"
(cd "$TOOLS/emitter-src"; git init -q;
 BLOOD_CACHE_DIR="$TOOLS/emitter-cache" "$BLOOD_BIN" check --offline --all-errors --db "$TOOLS/emitter-db";
 BLOOD_CACHE_DIR="$TOOLS/emitter-cache" "$BLOOD_BIN" build --offline --dev --db "$TOOLS/emitter-db" -o "$NATIVE")

mkdir "$TOOLS/combined-stage-src" "$TOOLS/combined-stage-bin"
cp "$B2R/native/stage/"*.blood "$TOOLS/combined-stage-src/"
STAGE="$TOOLS/combined-stage-bin/blood2rs-stage"
(cd "$TOOLS/combined-stage-src"; git init -q;
 BLOOD_CACHE_DIR="$TOOLS/combined-stage-cache" "$BLOOD_BIN" check --offline --all-errors --db "$TOOLS/combined-stage-db";
 BLOOD_CACHE_DIR="$TOOLS/combined-stage-cache" "$BLOOD_BIN" build --offline --dev --db "$TOOLS/combined-stage-db" -o "$STAGE")
sha256sum "$READER" "$SYNTAX" "$NATIVE" "$STAGE"
STAGE_SHA256=77774b1d10d6a6777637dccf5118c0d9838d4a51c66edf5e75e491042d978032
printf '%s  %s\n' "$STAGE_SHA256" "$STAGE" | sha256sum -c -
test "$("$STAGE" --runtime-source-snapshot "$HEME")" = \
 8ca66e6cbd03b9b89888f2d336ea4f405c47501a55eba11be07362236aed57aa
```

The corresponding verified ELF digests are:

| Tool | SHA-256 |
|---|---|
| semantic reader | `5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da` |
| catalog Surface reader | `1b0fdbadfd5d7609b09896324fa0a17b4026282a45557c452ad0799dca9b69ab` |
| native v24 emitter | `0e55192ca4f7d49860aa1efb52ba1eb6ab9384a3deccf19a8e77232bbd791bcb` |
| combined Stage (translation, Cargo/paired verification) | `77774b1d10d6a6777637dccf5118c0d9838d4a51c66edf5e75e491042d978032` |
| historical direct stage v2 (conversion only, not the new binary) | `4dbade094e492ff38f381b7d699d1cab9522e612b5daf87fe3eaad76f0b43ecd` |

The actual combined four-scope run used Git 2.56.1 with SHA-256
`97544cf49c1d8cd7e4963e396bea2b7a54c408992c7afbea6ecee013fe51a755`.
The runner also admits the separately reviewed Git 2.47.3 executable
`356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60`.
These are executable digests, not version-only compatibility claims. If these pins do not match, stop and
inspect the build rather than loosening the check. In the actual
conversion, the output must be outside *all* source checkouts and the
parent directories of the tool executables; the separate `RESULTS`
directory above is intentional.

## Current normal route: generate, Cargo-check, and run paired tests

With the exact verified binaries and a trusted populated offline Cargo
cache, use the following command. The initial producer build above may
use Python, but this normal execution does not. It uses the real original
Blood compiler and Rust/Cargo; it is not an OS isolation sandbox.

```sh
CARGO=/absolute/path/to/rust-1.100.1/bin/cargo
RUSTC=/absolute/path/to/rust-1.100.1/bin/rustc
TRUSTED_OFFLINE_CARGO_HOME=/absolute/path/to/prepared-cargo-home
# If necessary, populate this reviewed cache before the offline run.
(cd "$HEME"; RUSTC="$RUSTC" CARGO_HOME="$TRUSTED_OFFLINE_CARGO_HOME" "$CARGO" fetch --locked)
"$B2R/native/stage/run_native_verified_four.sh" \
 "$RESULTS/verified-four-native" "$HEME" "$SWITCHBLADE" "$BLOOD_SRC" "$BLOOD_BIN" \
 "$GIT_BIN" "$SYNTAX" "$READER" "$NATIVE" "$STAGE" "$STAGE_SHA256" \
 "$CARGO" "$RUSTC" "$CLANG" "$MOLD" "$TRUSTED_OFFLINE_CARGO_HOME"
```

The wrapper checks the exact compiler, reader, emitter, Rust/Cargo, Clang
and mold binary hashes; see [paired execution](PAIRED_TEST_EXECUTION.md)
for the checked identities and receipt structure. It resolves and checks
a new locked Cargo library, performs the original native Blood tests
without the verdict cache, checks that the generated Rust test list has
the same exact original identities, and runs the Rust library tests.
All scopes use dev, not release. One can append a scope name to run only
that scope. Use fresh outputs; memory/disk resource guards may refuse
under pressure. The cache must have no unreviewed Cargo config overrides.

Each completed scope has separate `conversion/`, `cargo/`, and `tests/`
receipts and raw records. The final `verified.tsv` row is emitted only
after all three commands succeed. `--verify-paired` remains a distinct
read-only validation of existing logs; it does not execute tests.

## Actual combined four-scope result

The reviewed combined Stage ELF listed above executed the entire shell-only
normal command against the unchanged pinned original project, on Linux
x86_64 with Rust/Cargo 1.100.1, official Blood 0.0.28, Clang 19.1.7 and
mold 2.37.1, using the dev profile and offline locked dependencies.
Each scope completed conversion, actual Cargo check, uncached original
native Blood tests, exact Rust test listing, and actual Rust tests.

| Scope | Emitted declarations | Fresh stage checks | Original Blood / Rust passes | Allocation guards |
|---|---:|---:|---:|---:|
| Spring | 81 | 1 | 16 / 16 | 16 |
| Matcher | 33 | 2 | 7 / 7 | 21 |
| Color/Text | 108 | 1 | 20 / 20 | 10 |
| Calc | 247 | 27 | 24 / 24 | 35 |
| Total scope executions | 469 | 31 | 67 / 67 | 82 |

All four newly generated Rust modules were byte-identical to the frozen
v24 Cargo-tested output, with no source or generated-Rust modifications.

| Scope | Generated Rust SHA-256 (unchanged from v24) |
|---|---|
| Spring | `58bb1f38bd03a0c6ed32184838f8632e07c3d2c26490863655b0ce3380015097` |
| Matcher | `1b9be70e27746e150712df6dc8f7f32fb7b501dd2c41727158bcbbeeff568f3d` |
| Color/Text | `6492a170017898b58cd91b7e11731a5ec4595764b8799d07f4b0fc9894bdc171` |
| Calc | `ebff19589a24a9bb64747ea3e162a066dff79c36f4662a64928a3bd028a734c3` |

The totals count scope executions (22 staged source-file instances); the
same original declaration/test/guard can appear in multiple scopes.
There are 452 distinct original declarations, 66 distinct original
tests, 76 distinct source guards and 20 distinct staged-source paths.
This rerun verifies the new native orchestration on the existing verified
scope, not additional unique coverage. It is separate from the older
277-original-test Python workflow and from read-only receipt replays.
No verdict-cache hits, host application/FFI/provider execution or whole
application Rust equivalence are claimed.

The source/dependency closure of the complete original workspace can
also be checked without a native GUI/host runtime (see
[the separate workspace check-only proof](README.md#complete-original-workspace-check-only)).
A complete whole-app conversion still needs checked concrete Instance,
provider/effect and FFI/host semantics and real target-platform integration
validation. A syntax or dependency check is not a substitute for those.

## Conversion only (no Rust compilation or tests)

Set the separate stock Blood compiler's std store and actual Clang
path as above. The inspected converter is a native ELF with explicit
fixed arguments for digest-pinned executables. Only the outer shell,
ordinary Linux utilities and Git/Blood tools are needed for this
conversion. Core outputs are not based on the optional old baseline.

```sh
"$HEME/scripts/blood2rs/native/stage/run_native_four.sh" \
 "$RESULTS/direct-four" "$HEME" "$SWITCHBLADE" "$BLOOD_SRC" "$BLOOD_BIN" \
 "$GIT_BIN" "$SYNTAX" "$READER" "$NATIVE" "$STAGE" "$STAGE_SHA256"
```

The runner checks the known producer binary and patch digests, as well
as the exact two upstream Git HEADs. The direct program also validates
executables, sources and stage outputs, transport identity, every
recognized old Surface field, actual checked test anchors, ValueBody
proof relationships, and exact allocation guard IDs and limits.
A new output directory is required; malformed, unavailable or
unsupported data makes the command fail closed. Use
`BASELINE=/absolute/path/to/v24/native-four` if those prior Cargo-tested
outputs are present; this adds a separate `cmp` after each conversion.
The runner accepts optional trailing scope names (`spring matcher color
calc`) and local resource-stop settings. For example, append `spring`
to run only that scope. The optional baseline has the layout
`$BASELINE/switchblade-spring/verified/crate/src/lib.rs` and analogous
paths for the other targets; it never supplies inputs to generation.

The historical v24-direct conversion-only executable also generated all
four modules byte-identically to the prior tested outputs. A conversion-only
invocation still performs no new Rust compilation or original test execution.

For an arbitrary *supported* spec, call the same native binary
directly with the `--translate` argument list in its usage; pass the
target specification digest, Git/Blood source and tool binary digests,
exact v23 semantic patch digest, and a new absolute output directory.
The scope must be an explicitly selected capability-free single
package; **not** a claim of arbitrary full-program support.

After success each scope has `receipt.json`, `stage/receipt.json`,
raw official check results and JSONL, independently projected reports,
checked audit and `generated.rs`. `rust_checked:false`,
`tests_executed:false` and `host_executed:false` are deliberate.
No Cargo project is synthesized by this path. Compare its generated
Rust with the prior tested output using the optional baseline as shown
above, or use the combined native verification command above.

## Historical v24 Python-assisted verification (comparison only)

The older [scope driver](../../native_scopes.py) remains available: it runs Cargo and the
same original named Blood and Rust tests. It uses Python for receipts,
provenance and orchestration; it does not emit Rust itself. This is a
separate execution of trusted original code, not a sandbox. Use Rust
1.100.1 and a trusted local Cargo dependency cache. Run `cargo fetch
--locked` once from the Heme root if the dependencies are not already
cached.

The actual v24 test proof used the stage-v5 executable SHA-256
`951a42aee949387c1684f04ac190bc5e1d7139f10b87fbc3a845c75cace2b5f4`.
To use that exact stage source from the repository, build the stage
package from the v24 publication commit:

```sh
V24=4592e594c34406395556190e052234065f632c3e344cc75feda26bb0e9e7c8ff
mkdir "$TOOLS/v24-stage-src" "$TOOLS/v24-stage-bin"
git -C "$HEME" archive "$V24" scripts/blood2rs/native/stage |
 tar -xf - --strip-components=4 -C "$TOOLS/v24-stage-src"
STAGE_V5="$TOOLS/v24-stage-bin/blood2rs-stage"
(cd "$TOOLS/v24-stage-src"; git init -q;
 BLOOD_CACHE_DIR="$TOOLS/v24-stage-cache" "$BLOOD_BIN" check --offline --all-errors --db "$TOOLS/v24-stage-db";
 BLOOD_CACHE_DIR="$TOOLS/v24-stage-cache" "$BLOOD_BIN" build --offline --dev --db "$TOOLS/v24-stage-db" -o "$STAGE_V5")
printf '%s  %s\n' 951a42aee949387c1684f04ac190bc5e1d7139f10b87fbc3a845c75cace2b5f4 "$STAGE_V5" | sha256sum -c -
(cd "$HEME"; cargo fetch --locked)
CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
 python3 -B "$B2R/native_scopes.py" --source "$SWITCHBLADE" --blood "$BLOOD_SRC" \
 --compiler "$BLOOD_BIN" --stage-exe "$STAGE_V5" --syntax-reader "$SYNTAX" \
 --semantic-reader "$READER" --adapter-patch "$F/compiler-v2.3-value.patch" \
 --native-emitter "$NATIVE" --out "$RESULTS/verified-four" --verify
```

The default profile is dev, matching the v24 scope proof. To repeat
that exact historical runtime source, run the scope driver from the
v24 publication checkout itself; the current repository includes a
subsequent tested percent-decoder lint correction. A successful rerun on
current main is a new observation, not a replay of the old execution.
See [the external target workflow](../../targets/README.md).
`compare_native_pipeline_v2.py` is an optional independent Python
evidence validator, not a conversion dependency. Full application
service/instance/effect/FFI and host integration remain outside this
verified subset.
