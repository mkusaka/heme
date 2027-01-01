#!/usr/bin/env bash
# Run from a private Blood workspace. Audit a closed test selection; execute none.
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
    ($selection[0] | .refused == .picked and .executed == 0 and .cached == 0 and .passed == 0 and
        all(.choices[]; .refusal == "Rust BIR test audit only; no test was executed"))
' "${reports[@]}" > /dev/null; then
    echo "incomplete or inconsistent BIR test audit; see $out/selection.json and $out/cases" >&2
    exit 1
fi
"$jq" -cs '{audited: ([.[].cases[]] | length), body_linked_ready: ([.[].cases[] | select(.body_linked_ready)] | length), executed: 0}' "${reports[@]}"
