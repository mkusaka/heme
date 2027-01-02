#!/usr/bin/env bash
# Exercise checked Report startup in audit-only mode, without building or running a test.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
if (( $# != 3 )); then
    echo 'usage: tests_report_audit.sh BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
bir=$(realpath "$1"); std=$(realpath "$2")
mkdir "$3"
work=$(realpath "$3")
mkdir -p "$work/ws/src" "$work/tmp" "$work/packages" "$work/cache" "$work/objects" "$work/audit"
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/packages" BLOOD_OBJ_CACHE="$work/objects" TMPDIR="$work/tmp"
export BLOOD_STD_STORE=0 BLOOD_BACKTRACE=0 BLOOD_NO_VERDICT_CACHE=1 BLOOD_TEST_COHORT=0 BLOOD_DEV_BACKEND=llvm
unset BLOOD_B2R_TEST_BUILD BLOOD_B2R_TEST_AUDIT_DIR BLOOD_B2R_REPORT_SHARED_ONLY
cd "$work/ws"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe" }\n' > package.blood
cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
cp "$here"/tests/report_audit/*_tests.blood src/
shasum -a 256 src/*_tests.blood > "$work/source.sha256"

jq=${JQ:-jq}
for fixture in drain padding seeded_arena; do
    audit="$work/audit/$fixture"
    mkdir "$audit"
    rc=0
    BLOOD_B2R_TEST_AUDIT_DIR="$audit" bir_step "$bir" --json --db "$work/db" test --offline --timeout 30 "src/${fixture}_tests.blood" \
        > "$work/$fixture.json" 2> "$work/$fixture.err" || rc=$?
    test "$rc" = 2
    test ! -s "$work/$fixture.err"
    "$jq" -e '.picked == 1 and .executed == 0 and .refused == 1 and .cached == 0 and
        (.choices | length == 1 and all(.[]; .observation == null and
            .refusal == "Rust BIR test audit only; no test was executed"))' "$work/$fixture.json" >/dev/null
    set -- "$audit"/*.json
    test "$#" = 1
    if [[ $fixture == drain ]]; then
        "$jq" -e '(.cases | length == 1 and .[0].body_linked_ready) and
            (.dispatch | .entry_linked_ready and .units == .local_ready and .units == .linked_ready)' "$1" >/dev/null
    elif [[ $fixture == seeded_arena ]]; then
        "$jq" -e '(.cases | length == 1 and .[0].body_linked_ready) and
            (.dispatch | (.entry_linked_ready | not) and .entry_dependency_blocker == null and
                (.entry_wrapper_refusal | contains("needs a plain (u64) -> u64 report dispatcher")))' "$1" >/dev/null
    else
        "$jq" -e '(.cases | length == 1 and (.[0].body_linked_ready | not)) and
            (.dispatch | (.entry_linked_ready | not) and (.blockers | any(.example |
                contains("src/padding_tests.blood:16:20") and contains("native internal padding freeze"))))' "$1" >/dev/null
    fi
done
shasum -a 256 -c "$work/source.sha256"
echo 'Checked Report audit separates body readiness from wrapper refusal and still refuses padded packet storage; no tests ran.'
