#!/usr/bin/env bash
# Set BLOOD_BIR_HEAVY on shared hosts. Each step takes its own scheduler slot.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then echo 'usage: tests.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR"

fixture() {
    mkdir -p "$work/$1/src"
    cd "$work/$1"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
    if [[ $# == 1 ]]; then cp "$here/tests/$1.blood" src/probe.blood; fi
}

paired() {
    local ref_rc=0 rs_rc=0
    bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference"
    "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1 || { tail -80 rust.log; return 1; }
    bir_step ./reference >ref.out 2>ref.err || ref_rc=$?
    bir_step ./rust/program >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    [[ $ref_rc == "$rs_rc" && $rs_rc == "$2" ]]
    printf '%s: status %s and stdout/stderr match\n' "$1" "$rs_rc"
}

refusal() {
    fixture "$1"
    bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference"
    if "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1; then
        echo "expected refusal: $1" >&2; return 1
    fi
    grep -F "$2" rust.log
    grep -F 'src/probe.blood:' rust.log
    [[ -z $(find rust -mindepth 1 -print -quit) ]]
}

entry_refusal() {
    fixture "$1"
    if bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference" > ref.log 2>&1; then
        echo "expected native entry refusal: $1" >&2; return 1
    fi
    if "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1; then
        echo "expected Rust entry refusal: $1" >&2; return 1
    fi
    grep -F 'program entry takes no parameters' ref.log
    grep -F "$2" rust.log
    grep -F 'src/probe.blood:' rust.log
    [[ -z $(find rust -mindepth 1 -print -quit) ]]
}

fixture unit
paired unit 0 ''
if RUSTC=/usr/bin/false "$here/convert.sh" "$bir" "$PWD/bir-db" '' rust-build-failed > rust-build-failed.log 2>&1; then
    echo 'expected Rust compiler failure' >&2
    exit 1
fi
grep -F 'Rust program for probe.main' rust-build-failed.log
[[ -z $(find rust-build-failed -mindepth 1 -print -quit) ]]
fixture arithmetic
paired arithmetic 45
fixture numeric_values
paired numeric_values 17
fixture array_values
paired array_values 27
fixture carry_values
paired carry_values 30
fixture lane_values
paired lane_values 19
fixture lane_operations
paired lane_operations 23
fixture lane_copy
paired lane_copy 29
fixture lane_bounds
paired lane_bounds 101
fixture generic
paired generic 7
"$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage fragment > inventory.log 2>&1 || { tail -80 inventory.log; exit 1; }
jq -e '.entry_linked_ready and .linked_ready > 0' coverage/coverage.json
[[ -s coverage/libblood_fragment.rlib ]]
fixture constants
paired constants 19
fixture places
paired places 42
fixture wide_view
paired wide_view 4
fixture sequence_array_slice
paired sequence_array_slice 22
fixture sequence_array_slice_oob
paired sequence_array_slice_oob 101
fixture call_inout
paired call_inout 11
fixture linked_service
paired linked_service 24
fixture aggregate
paired aggregate 3
fixture physical_values
paired physical_values 17
fixture failure_rows
paired failure_rows 41
fixture function_value
paired function_value 31
fixture indirect_conventions
paired indirect_conventions 27
fixture unwind_defer
paired unwind_defer 9
refusal stack_closure 'needs checked captured-environment storage'
refusal failure_owned 'requires typed drop glue'
fixture baked_record
paired baked_record 32
"$here/layouts.sh" "$bir" "$PWD/bir-db" '' layouts > layouts.log 2>&1 || { tail -80 layouts.log; exit 1; }
fixture sequence_headers
paired sequence_headers 5
fixture mixed_headers
paired mixed_headers 35
refusal sequence_growth 'unsupported BIR op StrPush'
