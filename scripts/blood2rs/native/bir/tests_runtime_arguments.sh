#!/usr/bin/env bash
# Compare the process arguments read through the linker's C runtime marker.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_runtime_arguments.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$4"
work=$(realpath "$4")
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir -p "$TMPDIR" "$BLOOD_OBJ_CACHE" "$work/case/src"
cd "$work/case"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
cp "$here/tests/runtime_arguments/process.blood" src/probe.blood
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/convert.sh" "$bir" bir-db probe.main rust

paired() {
    local expected=$1 ref_rc=0 rs_rc=0
    shift
    bir_step ./reference "$@" >ref.out 2>ref.err || ref_rc=$?
    bir_step ./rust/program "$@" >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    bir_native_status "runtime_arguments ($# words)" "$expected" "$ref_rc" "$rs_rc"
    printf 'runtime_arguments (%s words): status %s and stdout/stderr match\n' "$#" "$rs_rc"
}

paired 47 marker
paired 19
paired 1 other
paired 1 "$(printf '\377')"
