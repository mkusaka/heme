#!/usr/bin/env bash
# Pair the stock Libc C-string stack, heap and errno paths without adding a C shim.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
source "$here/steps.sh"
source "$here/native_probe_checks.sh"
if (( $# != 4 )); then
    printf 'usage: %s OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH\n' "$0" >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE" "$work/native-run" "$work/rust-run"
cp -R "$here/tests/host_ffi_cstr" "$work/case"
cd "$work/case"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
cp -R "$std" ./std
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/convert.sh" "$bir" bir-db probe.main rust
printf 'readonly input\n' > "$work/seed"
cp "$work/seed" "$work/native-run/present"
cp "$work/seed" "$work/rust-run/present"
ref_rc=0 rs_rc=0
(cd "$work/native-run"; bir_step "$work/case/reference") > "$work/native.out" 2> "$work/native.err" || ref_rc=$?
(cd "$work/rust-run"; bir_step "$work/case/rust/program") > "$work/rust.out" 2> "$work/rust.err" || rs_rc=$?
bir_native_status host_ffi_cstr 47 "$ref_rc" "$rs_rc"
cmp "$work/native.out" "$work/rust.out"
cmp "$work/native.err" "$work/rust.err"
cmp "$work/seed" "$work/native-run/present"
cmp "$work/seed" "$work/rust-run/present"
for dir in native-run rust-run; do
    if [[ -n $(find "$work/$dir" -mindepth 1 ! -name present -print -quit) ]]; then
        printf 'C string probe created unexpected files: %s\n' "$work/$dir" >&2
        exit 1
    fi
done
printf 'host_ffi_cstr: stack/heap open, platform errno and interior-NUL guard match (47)\n'
