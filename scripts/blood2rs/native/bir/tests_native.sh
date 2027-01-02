#!/usr/bin/env bash
# Differential test for C ABI lowering and unmodified package native sources.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
source "$(dirname "$0")/native_probe_checks.sh"
if (( $# != 4 )); then echo 'usage: tests_native.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp"
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"
cp -R "$here/tests/host_ffi" "$work/case"
cd "$work/case"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
cp -R "$std" ./std
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
"$here/convert.sh" "$bir" bir-db probe.main rust
ref_rc=0 rs_rc=0
./reference >ref.out 2>ref.err || ref_rc=$?
./rust/program >rs.out 2>rs.err || rs_rc=$?
diff -u ref.out rs.out
diff -u ref.err rs.err
bir_native_status host_ffi 47 "$ref_rc" "$rs_rc"
printf 'host_ffi: status %s and stdout/stderr match\n' "$rs_rc"

# A failed native build must propagate the source diagnostic and publish neither Rust nor binary.
printf '\n#error native object negative control\n' >> native/numeric.c
if "$here/convert.sh" "$bir" bir-db probe.main refused > refusal.log 2>&1; then
    echo 'expected refusal: native source compile failure' >&2; exit 1
fi
grep -F 'numeric.c:' refusal.log
grep -F 'native object negative control' refusal.log
bir_native_unpublished refused
