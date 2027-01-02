#!/usr/bin/env bash
# Differential test for record pointers and staged C target-width integers.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then echo 'usage: tests_native_record_ptr.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir "$TMPDIR"
cp -R "$here/tests/host_ffi_record_ptr" "$work/case"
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
[[ $ref_rc == 47 && $rs_rc == 47 ]]
printf 'host_ffi_record_ptr: status 47 and stdout/stderr match\n'

cp "$here/tests/host_unit/host_ffi_writable_tagged_record.blood" src/probe.blood
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
ref_rc=0
./reference || ref_rc=$?
[[ $ref_rc == 47 ]]
if "$here/convert.sh" "$bir" bir-db probe.main refused > refusal.log 2>&1; then
    echo 'expected refusal: writable C record requires tag validation' >&2; exit 1
fi
grep -E 'probe\.blood:[0-9]+:[0-9]+.*writable C record requires post-call tag validation or union freeze' refusal.log
[[ -z $(find refused -mindepth 1 -print -quit) ]]
