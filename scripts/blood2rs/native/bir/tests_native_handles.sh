#!/usr/bin/env bash
# Compare C data and function addresses, nullable arguments, and null result traps.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_handles.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
unset BIR_HANDLE_MODE

fixture() {
    cp -R "$here/tests/$1" "$work/$1"
    cd "$work/$1"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
}

paired() {
    local expected=$1 out=$2 ref_rc=0 rs_rc=0
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main "$out"
    ./reference >ref.out 2>ref.err || ref_rc=$?
    "./$out/program" >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "host_ffi_handles ($out)" "$expected" "$ref_rc" "$rs_rc"
    printf 'host_ffi_handles (%s): status %s and stdout/stderr match\n' "$out" "$rs_rc"
}

fixture host_ffi_handles
paired 47 rust
cp "$here/tests/native_controls/handle_null.blood" src/probe.blood
paired 101 rust-null
grep -F 'assertion_failed' rs.err

fixture host_ffi_export_handles
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
paired 47 rust
for control in param result some; do
    ref_rc=0 rs_rc=0
    BIR_HANDLE_MODE=$control ./reference >ref.out 2>ref.err || ref_rc=$?
    BIR_HANDLE_MODE=$control ./rust/program >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    grep -F 'assertion_failed' rs.err
    bir_native_status "host_ffi_export_handles ($control)" 101 "$ref_rc" "$rs_rc"
    printf 'host_ffi_export_handles (%s): status %s and stdout/stderr match\n' "$control" "$rs_rc"
done
