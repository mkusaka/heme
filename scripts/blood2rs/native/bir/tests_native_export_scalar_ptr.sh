#!/usr/bin/env bash
# Compare writable scalar C entry places, their guards and successful writeback.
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
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/pkgs" BLOOD_OBJ_CACHE="$work/objs" TMPDIR="$work/tmp"
export BLOOD_STD_STORE=0 BLOOD_BACKTRACE=0
unset PROBE_INVALID_TAG PROBE_WORDS_MODE
mkdir "$TMPDIR" "$BLOOD_OBJ_CACHE"

for name in words enum; do
    cp -R "$here/tests/host_ffi_export_scalar_ptr/$name" "$work/$name"
    cd "$work/$name"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" std
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    bash "$here/convert.sh" "$bir" bir-db probe.main rust
    if [[ $name == words ]]; then modes=(valid null alias); else modes=(valid invalid); fi
    for mode in "${modes[@]}"; do
        expected=101
        trap=advance
        if [[ $name == words ]]; then trap=adjust; fi
        if [[ $mode == valid ]]; then expected=47; fi
        envs=("PROBE_WORDS_MODE=$mode")
        if [[ $mode == invalid ]]; then envs+=(PROBE_INVALID_TAG=1); fi
        ref=0
        rs=0
        mkdir "$mode-native" "$mode-rust"
        (cd "$mode-native"; bir_step env "${envs[@]}" ../reference) > "$mode.native.out" 2> "$mode.native.err" || ref=$?
        (cd "$mode-rust"; bir_step env "${envs[@]}" ../rust/program) > "$mode.rust.out" 2> "$mode.rust.err" || rs=$?
        bir_native_status "$name/$mode" "$expected" "$ref" "$rs"
        cmp "$mode.native.out" "$mode.rust.out"
        cmp "$mode.native.err" "$mode.rust.err"
        if [[ $expected == 101 ]]; then
            grep -Fx "blood trap: assertion_failed in probe:probe.$trap (expr -1)" "$mode.rust.err"
        fi
        bir_native_unpublished "$mode-native"
        bir_native_unpublished "$mode-rust"
        printf '%s/%s: status %s and exact streams\n' "$name" "$mode" "$expected"
    done
done
