#!/usr/bin/env bash
# Preserve the compiler's deployment target and SDK even without package C inputs.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_deployment.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
if [[ $(uname -s) != Darwin ]]; then printf 'deployment: skipped (not macOS)\n'; exit 0; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp"
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"

fixture() {
    cd "$work/$1"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
}

mach_versions() {
    bir_step otool -l "$1" | awk '$1 == "minos" && !minos { minos=$2 } $1 == "sdk" && minos && !printed++ { print minos, $2 }'
}

paired() {
    local label=$1 expected_status=$2 expected_minos=$3 ref_rc=0 rs_rc=0 native_minos rust_minos native_sdk rust_sdk
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main rust
    read -r native_minos native_sdk <<<"$(mach_versions reference)"
    read -r rust_minos rust_sdk <<<"$(mach_versions rust/program)"
    if [[ $native_minos != "$expected_minos" || $rust_minos != "$native_minos" || -z $native_sdk || $rust_sdk != "$native_sdk" ]]; then
        printf 'deployment (%s): expected minos %s and matching SDK; native %s/%s, Rust %s/%s\n' \
            "$label" "$expected_minos" "$native_minos" "$native_sdk" "$rust_minos" "$rust_sdk" >&2
        exit 1
    fi
    ./reference >ref.out 2>ref.err || ref_rc=$?
    ./rust/program >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "deployment ($label)" "$expected_status" "$ref_rc" "$rs_rc"
    printf 'deployment (%s): native and Rust minos=%s, sdk=%s, status=%s, and streams match\n' "$label" "$native_minos" "$native_sdk" "$rs_rc"
}

mkdir -p "$work/default/src"
printf 'Package { name: "probe", entry: "probe.main" }\n' > "$work/default/package.blood"
cp "$here/tests/unit.blood" "$work/default/src/probe.blood"
fixture default
unset MACOSX_DEPLOYMENT_TARGET SDKROOT
paired no-native-inputs 0 15.0

cp -R "$here/tests/host_ffi" "$work/override"
fixture override
export MACOSX_DEPLOYMENT_TARGET=14.5.1
if [[ -n ${BIR_TEST_SDKROOT:-} ]]; then export SDKROOT="$BIR_TEST_SDKROOT"; fi
paired native-inputs 47 "$MACOSX_DEPLOYMENT_TARGET"

if SDKROOT="$work/missing.sdk" "$here/convert.sh" "$bir" bir-db probe.main no-sdk >no-sdk.log 2>&1; then
    echo 'converted with a missing SDK directory' >&2
    exit 1
fi
grep -E 'src/probe\.blood:.*no resolved macOS SDK directory' no-sdk.log
bir_native_unpublished no-sdk
