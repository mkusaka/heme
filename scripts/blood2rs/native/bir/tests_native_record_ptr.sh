#!/usr/bin/env bash
# Differential test for record pointers and staged C target-width integers.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_record_ptr.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
fixture() {
    cp -R "$here/tests/$1" "$work/$1"
    cd "$work/$1"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
}
paired() {
    local expected=$1 dest=$2 ref_rc=0 rs_rc=0
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main "$dest"
    ./reference >ref.out 2>ref.err || ref_rc=$?
    "./$dest/program" >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "${PWD##*/} ($dest)" "$expected" "$ref_rc" "$rs_rc"
    printf '%s (%s): status %s and stdout/stderr match\n' "${PWD##*/}" "$dest" "$rs_rc"
}

fixture host_ffi_export_integers
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
paired 47 rust

fixture host_ffi_record_ptr
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
paired 47 rust

cp "$here/tests/native_controls/writable_tagged_record.blood" src/probe.blood
paired 47 rust-tags
valid=$(<src/probe.blood)
needle='Native.flag(mut result, 0u8)'
for mode in 1 2; do
    invalid=${valid/"$needle"/"Native.flag(mut result, ${mode}u8)"}
    if [[ $invalid == "$valid" ]]; then
        printf 'record pointer negative control did not change the source (mode %s)\n' "$mode" >&2
        exit 1
    fi
    printf '%s\n' "$invalid" > src/probe.blood
    paired 101 "rust-bad-tag-$mode"
    grep -F 'assertion_failed' rs.err
done

cp "$here/tests/native_controls/record_ptr_projected.blood" src/probe.blood
paired 47 rust-projected
valid=$(<src/probe.blood)
invalid=${valid/'INDEX: u64 = 1u64'/'INDEX: u64 = 2u64'}
if [[ $invalid == "$valid" ]]; then
    printf 'projected record pointer bounds control did not change the source\n' >&2
    exit 1
fi
printf '%s\n' "$invalid" > src/probe.blood
paired 101 rust-projected-bounds
grep -E 'bounds_check .*src/probe\.blood:[0-9]+: index 2 out of bounds for len 2' rs.err
