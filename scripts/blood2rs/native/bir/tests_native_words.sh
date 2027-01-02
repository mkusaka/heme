#!/usr/bin/env bash
# Fieldless tag transport and checked handle copyback, including null and invalid tags.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_words.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
cp -R "$here/tests/host_ffi_words" "$work/case"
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
    bir_native_status "host_ffi_words ($dest)" "$expected" "$ref_rc" "$rs_rc"
    printf 'host_ffi_words (%s): status %s and stdout/stderr match\n' "$dest" "$rs_rc"
}

"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
paired 47 rust
valid=$(<src/probe.blood)
needle='MODE: u8 = 0u8'
for mode in 1 2 3 4; do
    invalid=${valid/"$needle"/"MODE: u8 = ${mode}u8"}
    if [[ $invalid == "$valid" ]]; then
        printf 'target-width integer negative control did not change the source (mode %s)\n' "$mode" >&2
        exit 1
    fi
    printf '%s\n' "$invalid" > src/probe.blood
    paired 101 "rust-bad-word-$mode"
    grep -F 'assertion_failed' rs.err
done
