#!/usr/bin/env bash
# Set BLOOD_BIR_HEAVY on shared hosts. Each step takes its own scheduler slot.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 || $# > 5 )); then
    echo 'usage: tests.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [all|traps|checked|shape|refusals|closures|budgets]' >&2
    exit 2
fi
case ${5:-all} in
    all|traps|checked|shape|refusals|closures|budgets) ;;
    *) echo "unknown BIR test group: $5" >&2; exit 2;;
esac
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
    grep -F "$2" rust.log | grep -F "${3:-src/probe.blood:}"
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

frame_shape() {
    # Inspect just the fixture function: a linked startup helper may have its own shell.
    awk -v fn="^pub[(]crate[)] fn f_[0-9]+_probe_probe_$1[(]" -v wanted="$2" '
        $0 ~ fn { seen++; inside = 1 }
        /^}/ { inside = 0 }
        inside && /let mut bb = 0u32;/ { dispatch++ }
        END { exit !(seen == 1 && dispatch == wanted) }
    ' rust/*.rs || { echo "$1: unexpected generated Rust frame shell" >&2; return 1; }
}

run_case() {
    local name=$1
    if (( jobs > 1 )); then
        export BLOOD_CACHE_DIR="$work/$name-cache" TMPDIR="$work/$name-tmp"
        mkdir "$TMPDIR"
    fi
    case $name in
        entry_param) entry_refusal "$name" "program parameters: a program's entry takes none"; return;;
        sequence_growth) refusal "$name" 'unsupported BIR op StrPush'; return;;
        task_packet_padding) refusal "$name" 'needs native internal padding freeze' 'src/probe.blood:16:20'; return;;
        failure_owned) refusal "$name" 'owned frame slot requires Blood drop/retain glue' 'src/probe.blood:9 '; return;;
    esac
    fixture "$name"
    case $name in
        unit)
            paired "$name" 0
            frame_shape main 0
            if RUSTC=/usr/bin/false "$here/convert.sh" "$bir" "$PWD/bir-db" '' rust-build-failed > rust-build-failed.log 2>&1; then
                echo 'expected Rust compiler failure' >&2
                return 1
            fi
            grep -F 'Rust program for probe.main' rust-build-failed.log
            [[ -z $(find rust-build-failed -mindepth 1 -print -quit) ]];;
        arithmetic) paired "$name" 45; frame_shape triangular 1;;
        generic)
            paired "$name" 7
            "$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage fragment > inventory.log 2>&1 || { tail -80 inventory.log; return 1; }
            jq -e '.entry_linked_ready and .linked_ready > 0 and .entry_body_blockers == [] and
                all(.blockers[]; (.only > 0) == (.only_example != null))' coverage/coverage.json
            [[ -s coverage/libblood_fragment.rlib ]];;
        constants) paired "$name" 19;;
        places) paired "$name" 42;;
        wide_view) paired "$name" 4;;
        call_inout) paired "$name" 11;;
        linked_service) paired "$name" 24;;
        aggregate) paired "$name" 3;;
        physical_values) paired "$name" 17;;
        baked_record)
            paired "$name" 32
            "$here/layouts.sh" "$bir" "$PWD/bir-db" '' layouts > layouts.log 2>&1 || { tail -80 layouts.log; return 1; };;
        sequence_headers) paired "$name" 5;;
        mixed_headers) paired "$name" 35;;
        sequence_array_slice) paired "$name" 22;;
        sequence_array_slice_oob) paired "$name" 101;;
        failure_rows) paired "$name" 41;;
        failure_large_row) paired "$name" 27;;
        failure_unit_row) paired "$name" 38;;
        failure_defer) paired "$name" 16;;
        function_value) paired "$name" 31;;
        stack_closure) paired "$name" 34;;
        task_packet) paired "$name" 17;;
        closure_failure) paired "$name" 26;;
        closure_view_signature) paired "$name" 33;;
        indirect_conventions) paired "$name" 27;;
        unwind_defer) paired "$name" 9;;
        step_budget_nested) paired "$name" 14;;
        step_budget_exhausted) paired "$name" 101;;
        heap_budget_pure) paired "$name" 8;;
        arithmetic_checked) paired "$name" 39;;
        trap_*|utf8_boundary) paired "$name" 101;;
        *) echo "unknown BIR test case: $name" >&2; return 2;;
    esac
}

jobs=${BLOOD_BIR_TEST_JOBS:-1}
if [[ ! $jobs =~ ^[1-9][0-9]?$ ]]; then
    echo 'BLOOD_BIR_TEST_JOBS must be an integer from 1 to 99' >&2
    exit 2
fi
traps=(trap_overflow trap_division trap_requires trap_ensures utf8_boundary)
checked=(arithmetic_checked trap_negation trap_signed_division)
budgets=(step_budget_nested step_budget_exhausted heap_budget_pure)
case ${5:-all} in
    traps) cases=("${traps[@]}");;
    checked) cases=("${checked[@]}");;
    shape) cases=(unit arithmetic);;
    refusals) cases=(entry_param sequence_growth task_packet_padding failure_owned);;
    closures) cases=(function_value stack_closure task_packet closure_failure closure_view_signature indirect_conventions unwind_defer task_packet_padding);;
    budgets) cases=("${budgets[@]}");;
    all) cases=(unit arithmetic generic constants places wide_view call_inout linked_service aggregate
        physical_values baked_record sequence_headers mixed_headers sequence_array_slice sequence_array_slice_oob failure_rows failure_large_row failure_unit_row failure_defer
        function_value stack_closure task_packet closure_failure closure_view_signature indirect_conventions unwind_defer "${checked[@]}" "${traps[@]}" "${budgets[@]}"
        entry_param sequence_growth task_packet_padding failure_owned);;
esac

# Start each case outside a conditional so failure inside it is still subject to errexit.
# Wait and collect all results even if one fixture refuses or produces different output.
failed=0
for ((i = 0; i < ${#cases[@]}; i += jobs)); do
    pids=()
    for ((j = i; j < i + jobs && j < ${#cases[@]}; j++)); do
        (run_case "${cases[j]}") > "$work/${cases[j]}.log" 2>&1 &
        pids+=("$!")
    done
    for ((k = 0; k < ${#pids[@]}; k++)); do
        name=${cases[i+k]}
        if ! wait "${pids[k]}"; then
            printf '%s: failed (see %s/%s.log)\n' "$name" "$work" "$name" >&2
            failed=$((failed + 1))
        fi
        cat "$work/$name.log"
    done
done
printf 'BIR probes: %s/%s passed, %s failed\n' "$((${#cases[@]} - failed))" "${#cases[@]}" "$failed"
(( failed == 0 ))
