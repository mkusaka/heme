#!/usr/bin/env bash
# Exercise the Blood command from outside either source checkout. No facts reader.
set -euo pipefail
if (( $# != 4 )) && { (( $# != 6 )) || [[ $5 != --local-std ]]; }; then
    echo 'usage: tests_front.sh BLOOD2RS OFFICIAL_BLOOD BIR_BUNDLE NEW_SCRATCH [--local-std PINNED_STD_SOURCE]' >&2
    exit 2
fi
local_std=
if (( $# == 6 )); then local_std=$(realpath "$6"); fi
here=$(cd "$(dirname "$0")" && pwd -P)
source "$here/steps.sh"
front=$(realpath "$1")
blood=$(realpath "$2")
bundle=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
export BLOOD2RS_BIR="$bundle/blood-bir" BLOOD2RS_STD_STORE="$bundle/std-store"
export BLOOD2RS_BIR_RT="${BLOOD2RS_BIR_RT:-$bundle/rt}"
# The independent fixture covers a frozen lock, unmodified workspace,
# a prebuilt C archive, C package flags, and Objective-C on macOS.
fixture="$here/tests/front_native"
cp -R "$fixture" "$work/project with spaces"
project="$work/project with spaces"
if [[ -n $local_std ]]; then
    # The test input uses a private local-std workspace. No original
    # fixture source or package is written, and conversion must preserve
    # even this test-only workspace manifest byte for byte.
    export BLOOD_STD_STORE=0 BLOOD2RS_STD_STORE=0
    cp -Rc "$local_std" "$project/std" 2>/dev/null || cp -R "$local_std" "$project/std"
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > "$project/workspace.blood"
fi
cp "$project/workspace.blood" "$work/input-workspace.blood"
mkdir "$work/clean" "$work/no-facts-tools"
for tool in jq python python3 blood-facts blood-syntax; do
    printf '%s\n' '#!/bin/sh' 'printf "unexpected conversion helper: %s\n" "$0" >&2' 'exit 88' > "$work/no-facts-tools/$tool"
    chmod +x "$work/no-facts-tools/$tool"
done
export PATH="$work/no-facts-tools:$PATH"
export BLOOD2RS_PKG_CACHE="$work/absent-pkg-cache"
# Provision a real archive as a package input. Neither conversion nor the
# later Cargo rebuild invokes these commands or rewrites the archive.
mkdir "$project/native/lib"
archive_flags=()
if [[ $(uname -s) == Darwin ]]; then archive_flags=(-mmacosx-version-min=11.0); fi
bir_step "${CC:-cc}" ${archive_flags[@]+"${archive_flags[@]}"} -c "$fixture/native/support.c" -o "$work/front_support.o"
bir_step "${AR:-ar}" crs "$work/libfront_support.a" "$work/front_support.o"
cp "$work/libfront_support.a" "$project/native/lib/"
cp -R "$project" "$work/reference-src"
git -C "$work/reference-src" init -q
(cd "$work/reference-src" && bir_step "$blood" build --offline --dev --db "$work/ref-db" -o "$work/reference" probe.main)
cd "$work/clean"
BLOOD_TOOLCHAIN=0.0.99 BLOOD_TOOLCHAIN_ACTIVE=0 \
    "$front" convert "$project" --entry probe.main --out "$work/cargo with spaces" --build
binary="$work/cargo with spaces/target/debug/blood2rs-output"
grep -F '"reason":"build-finished"' "$work/cargo with spaces/cargo-build.jsonl" > /dev/null
ref_rc=0 rs_rc=0
"$work/reference" > "$work/ref.out" 2> "$work/ref.err" || ref_rc=$?
"$binary" > "$work/rs.out" 2> "$work/rs.err" || rs_rc=$?
diff -u "$work/ref.out" "$work/rs.out"
diff -u "$work/ref.err" "$work/rs.err"
[[ $ref_rc == 47 && $rs_rc == "$ref_rc" ]]
if [[ -n $local_std ]]; then diff -ru -x lib -x std -x workspace.blood "$fixture" "$project"
else diff -ru -x lib "$fixture" "$project"; fi
cmp "$work/input-workspace.blood" "$project/workspace.blood"
staged="$work/cargo with spaces/.blood2rs/workspace"
cmp "$project/workspace.blood" "$staged/workspace.blood"
cmp "$project/package.lock" "$staged/package.lock"
cmp "$project/native/numeric.c" "$staged/native/numeric.c"
cmp "$project/native/numeric_objc.m" "$staged/native/numeric_objc.m"
cmp "$work/libfront_support.a" "$project/native/lib/libfront_support.a"
cmp "$work/libfront_support.a" "$staged/native/lib/libfront_support.a"
[[ ! -e $BLOOD2RS_PKG_CACHE ]]
printf 'Cargo native fixture: exit %s and stdout/stderr match\n' "$rs_rc"
# A standalone Cargo rebuild uses the copied runtime and native artifacts,
# not absolute paths to the original Cargo export or the Blood compiler.
mv "$work/cargo with spaces" "$work/relocated cargo"
(
    cd "$work/relocated cargo"
    if [[ -s macos-deployment-target.txt ]]; then export MACOSX_DEPLOYMENT_TARGET=11.0; fi
    if [[ -s macos-sdk-root.txt ]]; then export SDKROOT="$work/nonexistent-sdk"; fi
    BLOOD2RS_BIR="$work/nonexistent-compiler" bir_step "${CARGO:-cargo}" build --offline --target-dir "$work/rebuild-target"
)
rebuild_rc=0
"$work/rebuild-target/debug/blood2rs-output" > "$work/rebuild.out" 2> "$work/rebuild.err" || rebuild_rc=$?
diff -u "$work/ref.out" "$work/rebuild.out"
diff -u "$work/ref.err" "$work/rebuild.err"
[[ $rebuild_rc == "$ref_rc" ]]

# Production optimization must preserve the same native ABI and entry behavior.
(
    cd "$work/relocated cargo"
    BLOOD2RS_BIR="$work/nonexistent-compiler" bir_step "${CARGO:-cargo}" build --offline --release --target-dir "$work/rebuild-target"
)
release_rc=0
"$work/rebuild-target/release/blood2rs-output" > "$work/release.out" 2> "$work/release.err" || release_rc=$?
diff -u "$work/ref.out" "$work/release.out"
diff -u "$work/ref.err" "$work/release.err"
if [[ $release_rc != "$ref_rc" ]]; then
    printf 'Cargo release exit status: Blood %s, Rust %s\n' "$ref_rc" "$release_rc" >&2
    exit 1
fi
printf 'Cargo release fixture: exit %s and stdout/stderr match\n' "$release_rc"

macho_build_field() {
    otool -l "$1" | awk -v field="$2" '$1 == "cmd" { build = ($2 == "LC_BUILD_VERSION") } build && $1 == field { print $2 }'
}
if [[ -s "$work/relocated cargo/macos-deployment-target.txt" ]]; then
    native_minos=$(macho_build_field "$work/reference" minos)
    cargo_minos=$(macho_build_field "$work/rebuild-target/debug/blood2rs-output" minos)
    [[ -n $native_minos && $native_minos == "$cargo_minos" ]]
    printf 'Mach-O deployment floor matches: %s\n' "$native_minos"
fi
if [[ -s "$work/relocated cargo/macos-sdk-root.txt" ]]; then
    native_sdk=$(macho_build_field "$work/reference" sdk)
    cargo_sdk=$(macho_build_field "$work/rebuild-target/debug/blood2rs-output" sdk)
    [[ -n $native_sdk && $native_sdk == "$cargo_sdk" ]]
    printf 'Mach-O SDK version matches: %s\n' "$native_sdk"
fi

cargo=${CARGO:-cargo}
linker=$(<"$work/relocated cargo/native-linker.txt")
[[ -n $linker ]]
mkdir "$work/other-linker"
# Keep the basename: multicall system linker shims dispatch by argv[0].
alias="$work/other-linker/${linker##*/}"
ln -s "$linker" "$alias"
host=$("$cargo" -vV | awk '/^host: / {print $2}')
[[ $(<"$work/relocated cargo/bir-target.txt") == "$host" ]]
host_linker=$(printf '%s' "$host" | tr '[:lower:]-' '[:upper:]_')
if (
    cd "$work/relocated cargo"
    bir_step env "CARGO_TARGET_${host_linker}_LINKER=$alias" "$cargo" build --offline --target-dir "$work/override-target"
) > "$work/override.log" 2>&1; then
    echo 'expected refusal: native linker differs from compiler receipt' >&2
    exit 1
fi
grep -F 'Cargo must use the compiler-selected native linker' "$work/override.log"

# Invoke the generated Cargo build script with a different target, without
# requiring that cross target's Rust std or C toolchain on the host.
build_script="$work/build-script-probe"
bir_step "${RUSTC:-rustc}" --edition=2024 "$work/relocated cargo/build.rs" -o "$build_script"
if TARGET=wasm32-unknown-unknown RUSTC_LINKER="$linker" CARGO_MANIFEST_DIR="$work/relocated cargo" \
    "$build_script" > "$work/wrong-target.log" 2>&1; then
    echo 'expected refusal: Cargo target differs from the checked BIR target' >&2
    exit 1
fi
grep -F 'Cargo target must match the checked BIR layout' "$work/wrong-target.log"
if [[ -s "$work/relocated cargo/macos-deployment-target.txt" ]]; then
    if TARGET="$host" MACOSX_DEPLOYMENT_TARGET=0.0 RUSTC_LINKER="$linker" CARGO_MANIFEST_DIR="$work/relocated cargo" \
        "$build_script" > "$work/wrong-deployment.log" 2>&1; then
        echo 'expected refusal: Cargo deployment target differs from the checked native link plan' >&2
        exit 1
    fi
    grep -F 'Cargo deployment target must match the checked native link receipt' "$work/wrong-deployment.log"
fi
if [[ -s "$work/relocated cargo/macos-sdk-root.txt" ]]; then
    deployment=$(<"$work/relocated cargo/macos-deployment-target.txt")
    if TARGET="$host" MACOSX_DEPLOYMENT_TARGET="$deployment" SDKROOT="$work/nonexistent-sdk" RUSTC_LINKER="$linker" \
        CARGO_MANIFEST_DIR="$work/relocated cargo" "$build_script" > "$work/wrong-sdk.log" 2>&1; then
        echo 'expected refusal: Cargo SDK differs from the checked native link plan' >&2
        exit 1
    fi
    grep -F 'Cargo SDK root must match the checked native link receipt' "$work/wrong-sdk.log"
fi

if BLOOD2RS_CARGO=/usr/bin/true "$front" convert "$project" --entry probe.main --out "$work/no-cargo-receipt" --build > "$work/no-cargo-receipt.log" 2>&1; then
    echo 'expected refusal: Cargo succeeded without producing a build receipt or executable' >&2
    exit 1
fi
grep -F 'missing Cargo build-finished receipt' "$work/no-cargo-receipt.log"
[[ -f $work/no-cargo-receipt/Cargo.toml && ! -e $work/no-cargo-receipt/cargo-build.jsonl && ! -e $work/no-cargo-receipt/cargo-failure.jsonl && ! -e $work/no-cargo-receipt/target ]]

# The compiler can lower this checked program, but Cargo's final link cannot
# succeed if its required package archive is absent.
cp -R "$project" "$work/missing-archive"
rm "$work/missing-archive/native/lib/libfront_support.a"
if "$front" convert "$work/missing-archive" --entry probe.main --out "$work/unlinked" --build > "$work/unlinked.log" 2>&1; then
    echo 'expected refusal: native package archive is missing at Rust link' >&2
    exit 1
fi
grep -F 'front_support' "$work/unlinked.log" > /dev/null
grep -F '"reason":"build-finished","success":false' "$work/unlinked/cargo-failure.jsonl"
[[ -f $work/unlinked/bir-audit.json && ! -e $work/unlinked/bir-refusal.json && ! -e $work/unlinked/cargo-build.jsonl ]]
[[ ! -e $work/unlinked/target/debug/blood2rs-output ]]

if "$front" convert "$project" --entry no_such_entry.main --out "$work/unknown" --build > "$work/unknown.log" 2>&1; then
    echo 'expected refusal: nonexistent compiler entry' >&2
    exit 1
fi
grep -F 'no_such_entry.main' "$work/unknown.log"
grep -F -x -f "$work/unknown/bir-refusal.json" "$work/unknown.log" > /dev/null
[[ ! -e $work/unknown/bir-audit.json && ! -e $work/unknown/Cargo.toml && ! -e $work/unknown/target ]]

cp -R "$project" "$work/future-pin"
if [[ -n $local_std ]]; then members='["std", "."]'; else members='["."]'; fi
printf 'Workspace { toolchain: "0.0.99", members: %s }\n' "$members" > "$work/future-pin/workspace.blood"
if BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_ACTIVE=1 "$front" convert "$work/future-pin" --entry probe.main \
    --out "$work/future-pin-rust" --build > "$work/future-pin.log" 2>&1; then
    echo 'expected refusal: a different project toolchain must not use the selected patched compiler' >&2
    exit 1
fi
grep -E 'toolchain.*0\.0\.99|Blood 0\.0\.99' "$work/future-pin.log"
[[ ! -e $work/future-pin-rust/Cargo.toml && ! -e $work/future-pin-rust/target ]]

cp -R "$project" "$work/bad-native"
printf '\n#error native object negative control\n' >> "$work/bad-native/native/numeric.c"
if "$front" convert "$work/bad-native" --entry probe.main --out "$work/refused" --build > "$work/refused.log" 2>&1; then
    echo 'expected refusal: invalid native input' >&2
    exit 1
fi
grep -F 'numeric.c:' "$work/refused.log"
grep -F 'native object negative control' "$work/refused.log"
grep -F -x -f "$work/refused/bir-refusal.json" "$work/refused.log" > /dev/null
[[ ! -e $work/refused/bir-audit.json && ! -e $work/refused/Cargo.toml && ! -e $work/refused/target ]]

if "$front" convert "$project" --entry probe.main --out "$project/invalid" > "$work/nested.log" 2>&1; then
    echo 'expected refusal: output nested in source workspace' >&2
    exit 1
fi
grep -F 'output must be outside the source workspace' "$work/nested.log"
[[ ! -e $project/invalid ]]

mkdir "$work/protected-store" "$work/protected-cache"
if BLOOD2RS_STD_STORE="$work/protected-store" "$front" convert "$project" --entry probe.main --out "$work/protected-store/invalid" > "$work/nested-store.log" 2>&1; then
    echo 'expected refusal: output nested in the input std store' >&2
    exit 1
fi
grep -F 'output must be outside the sealed std store' "$work/nested-store.log"
if BLOOD2RS_PKG_CACHE="$work/protected-cache" "$front" convert "$project" --entry probe.main --out "$work/protected-cache/invalid" > "$work/nested-cache.log" 2>&1; then
    echo 'expected refusal: output nested in the input package cache' >&2
    exit 1
fi
grep -F 'output must be outside the package cache' "$work/nested-cache.log"
[[ ! -e $work/protected-store/invalid && ! -e $work/protected-cache/invalid ]]

ln -s "$work/never-created" "$work/dangling"
if "$front" convert "$project" --entry probe.main --out "$work/dangling" > "$work/dangling.log" 2>&1; then
    echo 'expected refusal: dangling symlink as output' >&2
    exit 1
fi
grep -F 'cannot create fresh directory:' "$work/dangling.log"
[[ -L $work/dangling && ! -e $work/never-created ]]

BLOOD2RS_SYNTAX="$work/not-a-reader" "$front" convert "$project" --entry probe.main --out "$work/source" --route source > "$work/source.log" 2>&1 && {
    echo 'expected the explicit source route to require its configured Surface reader' >&2
    exit 1
}
grep -F 'not-a-reader' "$work/source.log"
[[ ! -e $work/source ]]
