#!/usr/bin/env bash
# Differential test and refusal control for borrowed C slice arguments.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_slices.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
cp -R "$here/tests/host_ffi_slices" "$work/case"
cd "$work/case"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
cp -R "$std" ./std
paired() {
    local expected=$1 dest=$2 ref_rc=0 rs_rc=0
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main "$dest"
    ./reference >ref.out 2>ref.err || ref_rc=$?
    "./$dest/program" >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "host_ffi_slices ($dest)" "$expected" "$ref_rc" "$rs_rc"
    printf 'host_ffi_slices (%s): status %s and stdout/stderr match\n' "$dest" "$rs_rc"
}

"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
paired 47 rust

# Check after the call, before the first typed bool load.
cp "$here/tests/native_controls/writable_bool.blood" src/probe.blood
paired 47 rust-bool
valid=$(<src/probe.blood)
invalid=${valid/0u8/1u8}
if [[ $invalid == "$valid" ]]; then
    printf 'invalid bool slice control did not change the source\n' >&2
    exit 1
fi
printf '%s\n' "$invalid" > src/probe.blood
paired 101 rust-bad-bool
grep -F 'assertion_failed' rs.err

# Layouts that may need union-backed padding freeze still fail closed.
cp "$here/tests/native_controls/writable_padded_slice.blood" src/probe.blood
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
ref_rc=0
./reference || ref_rc=$?
bir_native_status host_ffi_padded_slice 47 "$ref_rc"
if "$here/convert.sh" "$bir" bir-db probe.main refused-padding > refusal-padding.log 2>&1; then
    echo 'expected refusal: writable C slice with padding' >&2; exit 1
fi
grep -E 'probe\.blood:[0-9]+:[0-9]+.*writable C slice element may require union freeze' refusal-padding.log
bir_native_unpublished refused-padding
