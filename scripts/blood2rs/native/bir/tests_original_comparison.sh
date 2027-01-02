#!/usr/bin/env bash
# Synthetic parser controls only. No test execution or compiler claims.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/bir-original-comparison.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
jq=${JQ:-jq}
paths='["src/example_tests.blood","src/another_tests.blood"]'
compare() { "$jq" -se --argjson scope "$paths" -f "$here/compare-original-tests.jq" "$@"; }
modify() { "$jq" "$1" "$work/native.json" > "$work/rust.json"; }
reject() {
    if compare "$work/native.json" "$work/rust.json" > "$work/out.json" 2> "$work/error"; then
        echo "Unexpected comparison success: $1" >&2
        exit 1
    fi
    test ! -s "$work/out.json"
}

"$jq" -n '
    def choice($id; $path; $stop; $detail):
        {id:$id, name:("test " + $id), path:$path, cached:false, refusal:"", cone:"baseline",
         engine:"native", limit_ms:30000, first:0, cases:1, widths:[], tape:false, fibers:false,
         observation:{engine:"native", ran:1, stop:$stop, detail:$detail, stdout:"", stderr:""}};
    {listing:false, cached:0, target:"aarch64-apple-darwin", release:false, guard:"default", sanitizer:"none",
     picked:2, executed:2, refused:0, refusals:[], exclusions:[], passed:1, failed:0, skipped:1, ok:true, exit_code:0, choices:[
         choice("7:1"; "src/example_tests.blood"; "Complete"; ""),
         choice("7:2"; "src/another_tests.blood"; "Skipped"; "reason with \t and \n")
     ]}
' > "$work/native.json"

modify '.choices |= reverse | .choices[0].cone="changed"'
compare "$work/native.json" "$work/rust.json" | "$jq" -e '.counts | .equal==2 and .cone_changed==1 and .different==0 and .rust_ran==2' > /dev/null

modify '.choices[1].observation.detail += "!"'
compare "$work/native.json" "$work/rust.json" | "$jq" -e '.counts.different==1 and (.rows[]|select(.class=="different")|.behavior_changed==["detail"])' > /dev/null

modify '.choices[1] |= (.refusal="src/probe.blood:3:5: not supported" | .observation=null) | .executed=1 | .refused=1 | .refusals=[(.choices[1]|{name,why:.refusal})] | .skipped=0 | .ok=false | .exit_code=2'
compare "$work/native.json" "$work/rust.json" | "$jq" -e '.counts | .rust_ran==1 and .refused==1 and .equal==1' > /dev/null

modify '.choices[1] |= (.observation.ran=0) | .executed=1 | .skipped=0 | .ok=false | .exit_code=2'
compare "$work/native.json" "$work/rust.json" | "$jq" -e '.counts | .rust_ran==1 and .unrun==1 and .refused==0' > /dev/null

modify '.choices[0].limit_ms=60000'; reject 'different child deadline'
modify '.choices[0].id="7:2"'; reject 'duplicate identity'
modify '.choices[0].path="src/unselected_tests.blood"'; reject 'different source path'
modify '.cached=1 | .choices[0].cached=true'; reject 'cached report'
modify '.executed=1'; reject 'inconsistent execution count'
modify '.target="x86_64-unknown-linux-gnu"'; reject 'different target'
modify '.choices[0].observation.engine="vm"'; reject 'different observed engine'
modify '.choices[0].cases=2'; reject 'partial completion'
modify '.passed=2'; reject 'contradictory summary verdict counts'
modify '.exit_code=1'; reject 'contradictory aggregate exit status'
modify 'del(.refusals)'; reject 'missing aggregate refusal list'
modify '.refusals=[{name:"selection",why:"reported but not counted"}]'; reject 'unaccounted refusal notice'
modify '.refused=1 | .ok=false | .exit_code=2'; reject 'refusal total without notice'
modify '.exclusions=[{name:"excluded",why:null}] | .skipped=2'; reject 'malformed exclusion notice'

modify '(.choices[].limit_ms)=1000 | .choices[0].observation |= (.stop="Timeout" | .detail="case timed out after 1000 ms") | .passed=0 | .failed=1 | .ok=false | .exit_code=1'
if compare "$work/rust.json" "$work/rust.json" > /dev/null 2>&1; then
    echo 'Unexpected comparison success without an explicit non-default deadline' >&2
    exit 1
fi
"$jq" -se --argjson scope "$paths" --argjson deadline_ms 1000 -f "$here/compare-original-tests.jq" \
    "$work/rust.json" "$work/rust.json" | "$jq" -e '.counts.equal==2 and (.rows|any(.rust_stop=="Timeout"))' > /dev/null

compare_ids() {
    "$jq" -se --argjson scope "$paths" --argjson expected_ids "$1" \
        -f "$here/compare-original-tests.jq" "$work/native.json" "$work/native.json"
}
compare_ids '["7:2","7:1"]' | "$jq" -e '.counts.equal==2' > /dev/null
for ids in '["7:1","7:2","7:3"]' '["7:1","7:1"]' null; do
    if compare_ids "$ids" > "$work/out.json" 2> "$work/error"; then
        echo "Unexpected comparison success for expected IDs: $ids" >&2
        exit 1
    fi
    test ! -s "$work/out.json"
done

# Equality of two malformed plans is not evidence of equal execution plans.
for mutation in 'del(.first)' '.first=-1' '.widths=["64"]' 'del(.tape)' '.fibers=0' '.engine="vm" | .observation.engine="vm"'; do
    modify ".choices[0] |= ($mutation)"
    if compare "$work/rust.json" "$work/rust.json" > "$work/out.json" 2> "$work/error"; then
        echo "Unexpected comparison success for malformed plan: $mutation" >&2
        exit 1
    fi
    test ! -s "$work/out.json"
done

printf '%s\n' 'Original test comparison: six positive controls and twenty-four refusals passed'
