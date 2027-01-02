#!/usr/bin/env bash
# Pair the native C argv table, NUL guards, and release path.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native_argv.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$4"
work=$(realpath "$4")
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
cp -R "$here/tests/host_ffi_argv" "$work/case"
cd "$work/case"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
"$here/convert.sh" "$bir" bir-db probe.main rust

paired() {
    local expected=$1 ref_rc=0 rs_rc=0
    shift
    bir_step ./reference "$@" >ref.out 2>ref.err || ref_rc=$?
    bir_step ./rust/program "$@" >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "native argv ($# control words)" "$expected" "$ref_rc" "$rs_rc"
    printf 'native argv (%s control words): status %s and stdout/stderr match\n' "$#" "$rs_rc"
}

paired 47
paired 22 invalid
