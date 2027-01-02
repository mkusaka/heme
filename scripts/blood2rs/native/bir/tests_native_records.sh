#!/usr/bin/env bash
# Exercise both homogeneous registers and an indirect record on the native C ABI.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_records.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
unset BIR_RECORD_MODE
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"

fixture() {
    cp -R "$here/tests/$1" "$work/$1"
    cd "$work/$1"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    ref_rc=0
    ./reference >ref.out 2>ref.err || ref_rc=$?
    bir_native_status "$1" 47 "$ref_rc"
}

fixture host_ffi_records
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
"$here/convert.sh" "$bir" bir-db probe.main rust
rs_rc=0
./rust/program >rs.out 2>rs.err || rs_rc=$?
diff -u ref.out rs.out
diff -u ref.err rs.err
bir_native_status host_ffi_records 47 "$ref_rc" "$rs_rc"
printf 'host_ffi_records: status %s and stdout/stderr match\n' "$rs_rc"

for control in null invalid count overflow bad-slice-tag; do
    ref_rc=0 rs_rc=0
    BIR_RECORD_MODE=$control ./reference >ref.out 2>ref.err || ref_rc=$?
    BIR_RECORD_MODE=$control ./rust/program >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "host_ffi_records ($control)" 101 "$ref_rc" "$rs_rc"
    printf 'host_ffi_records (%s): status %s and stdout/stderr match\n' "$control" "$rs_rc"
done

fixture host_ffi_record_padding
if "$here/convert.sh" "$bir" bir-db probe.main refused > refusal.log 2>&1; then
    echo 'expected refusal: C by-value record padding' >&2; exit 1
fi
grep -E 'probe\.blood:[0-9]+.*C by-value record padding requires explicit byte transport' refusal.log
bir_native_unpublished refused
