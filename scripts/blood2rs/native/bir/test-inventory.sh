#!/usr/bin/env bash
# Run from a private Blood workspace. Audit a closed test selection; execute none.
# BLOOD_BIR_NATIVE_TEST_SELECTION optionally points to the passing official
# Blood `--json test` receipt for those same targets (with caching disabled).
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 )); then
    echo 'usage: test-inventory.sh BLOOD_BIR DATABASE NEW_OUTPUT_DIRECTORY TEST_TARGET ...' >&2
    exit 2
fi
bir=$(realpath "$1")
db=$2
out=$3
shift 3
for target in "$@"; do
    if [[ -z $target || $target == -* ]]; then echo 'test inventory accepts positional targets only' >&2; exit 2; fi
done
mkdir "$out"
out=$(realpath "$out")
mkdir "$out/cases"
if bir_step env BLOOD_TEST_COHORT=0 BLOOD_NO_VERDICT_CACHE=1 BLOOD_DEV_BACKEND=llvm BLOOD_B2R_TEST_AUDIT_DIR="$out/cases" \
    "$bir" --json --db "$db" test --offline "$@" > "$out/selection.json" 2> "$out/selection.stderr"; then
    echo 'expected the audit-only refusal from the test runner' >&2
    exit 1
fi
shopt -s nullglob
reports=("$out/cases/"*.json)
jq=${JQ:-jq}
if (( ${#reports[@]} == 0 )); then
    echo "no selected test produced BIR coverage; see $out/selection.json and $out/selection.stderr" >&2
    exit 1
fi
if ! "$jq" -es --slurpfile selection "$out/selection.json" '
    ([.[].cases[] | {id, name}] | sort_by(.id, .name)) as $audited |
    ($selection[0].choices | map({id, name}) | sort_by(.id, .name)) as $picked |
    ($selection | length) == 1 and $audited == $picked and
    ($audited | length) == $selection[0].picked and
    ($picked | map(.id) | unique | length) == ($picked | length) and
    ($selection[0].target | type == "string" and length > 0) and
    all(.[];
        .dispatch.target == $selection[0].target and
        (.dispatch.entry_linked_ready | type) == "boolean" and
        (.cases | length) > 0 and
        all(.cases[]; (.body_linked_ready | type) == "boolean" and
            (.run_id | type == "string" and test("^[0-9a-f]{64}$"))) and
        (.dispatch.entry_linked_ready == false or all(.cases[]; .body_linked_ready))) and
    ($selection[0] | .refused == .picked and .executed == 0 and .cached == 0 and .passed == 0 and
        all(.choices[]; .refusal == "Rust BIR test audit only; no test was executed"))
' "${reports[@]}" > /dev/null; then
    echo "incomplete or inconsistent BIR test audit; see $out/selection.json and $out/cases" >&2
    exit 1
fi
if [[ -n ${BLOOD_BIR_NATIVE_TEST_SELECTION:-} ]]; then
    if ! "$jq" -es --slurpfile native "$BLOOD_BIR_NATIVE_TEST_SELECTION" '
        def identities: [.choices[] | {id, name, path}] | sort_by(.id, .name, .path);
        def execution_config: {target, release, guard, sanitizer, scope, requested_engine};
        def case_plan: [.choices[] | {id, engine, tier, limit_ms, cases, depth, first, widths, tape, fibers, process}] | sort_by(.id);
        ($native | length) == 1 and
        ($native[0] | execution_config) == (.[0] | execution_config) and
        ($native[0] | case_plan) == (.[0] | case_plan) and
        ($native[0] | .ok == true and .exit_code == 0 and
            (.target | type == "string" and length > 0) and (.release | type == "boolean") and
            (.guard | type == "string") and (.sanitizer | type == "string") and
            (.scope | type == "string" and length > 0) and (.requested_engine | type == "string" and length > 0) and
            all(.choices[]; (.engine | type == "string" and length > 0) and
                (.limit_ms | type == "number" and . >= 0 and floor == .)) and
            .picked > 0 and .picked == (.choices | length) and .passed == .picked and .executed == .picked and
            .failed == 0 and .cached == 0 and .refused == 0) and
        ($native[0] | identities) == (.[0] | identities)
    ' "$out/selection.json" > /dev/null; then
        echo "BIR audit does not match a passing native test selection; see $out/selection.json and $BLOOD_BIR_NATIVE_TEST_SELECTION" >&2
        exit 1
    fi
fi
"$jq" -cs '{
    audited: ([.[].cases[]] | length),
    body_linked_ready: ([.[].cases[] | select(.body_linked_ready)] | length),
    dispatches: length,
    dispatch_linked_ready: ([.[] | select(.dispatch.entry_linked_ready)] | length),
    executed: 0
}' "${reports[@]}"
