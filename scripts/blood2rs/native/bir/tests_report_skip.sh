#!/usr/bin/env bash
# Exercise the checked Skip edge through a real POSIX Report cohort.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
if (( $# != 4 )); then
    echo 'usage: tests_report_skip.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
mkdir -p "$work"/{ws/src,tmp,retained}
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/packages" BLOOD_OBJ_CACHE="$work/objects" TMPDIR="$work/tmp"
export BLOOD_STD_STORE=0 BLOOD_BACKTRACE=0 BLOOD_NO_VERDICT_CACHE=1 BLOOD_DEV_BACKEND=llvm
export BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1
export RETAIN="$work/retained" REAL_BUILDER="$here/build-test-report.sh"
unset BLOOD_B2R_TEST_AUDIT_DIR BLOOD_B2R_TEST_BUILD BLOOD_BIR_REPORT_OPT_LEVEL
cd "$work/ws"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe" }\n' > package.blood
cp -Rc "$std" std 2>/dev/null || cp -R "$std" std
fixture=src/skip_report_contract_tests.blood
cp "$here/tests/test_reports/skip_report_contract_tests.blood" "$fixture"
shasum -a 256 "$fixture" > "$work/source.sha256"

cat > "$work/retain-builder" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
"$REAL_BUILDER" "$@"
printf '%s\n' "$2" >> "$RETAIN/builds"
cp -p "$2" "$RETAIN/report"
SH
chmod +x "$work/retain-builder"

jq=${JQ:-jq}
run_report() {
    local exe=$1 tag=$2 builder=$3 rc=0
    bir_step env BLOOD_B2R_TEST_BUILD="$builder" "$exe" --json --db "$work/db" test --offline --engine native "$fixture" \
        > "$work/$tag.json" 2> "$work/$tag.err" || rc=$?
    [[ $rc == 1 && ! -s $work/$tag.err ]]
    "$jq" -eS 'select(.picked == 4 and .executed == 4 and .skipped == 1 and .failed == 2 and .passed == 1 and .cached == 0 and .refused == 0) |
        .choices | map(select(.limit_ms == 30000 and .observation.ran == 1) | {id,name,path,limit_ms,observation}) |
        sort_by(.id) | select(length == 4)' "$work/$tag.json" > "$work/$tag.verdict"
}
run_report "$blood" native ''
run_report "$bir" rust "$work/retain-builder"
cmp "$work/native.verdict" "$work/rust.verdict"
shasum -a 256 -c "$work/source.sha256"
[[ $(wc -l < "$RETAIN/builds") -eq 1 ]]

cd "$RETAIN"
id=$("$jq" -er '.choices[] | select(.observation.stop == "Skipped") | .id' "$work/rust.json")
rc=0; bir_step env -u BLOOD_TEST_DONE ./report "$id" > no-marker.out 2> no-marker.err || rc=$?
[[ $rc == 1 && ! -s no-marker.out && -s no-marker.err ]]
printf existing > existing.done
rc=0; bir_step env BLOOD_TEST_DONE="$RETAIN/existing.done" ./report "$id" > existing.out 2> existing.err || rc=$?
[[ $rc == 1 && ! -s existing.out ]]
cmp existing.done <(printf existing)
cmp no-marker.err existing.err
rc=0; bir_step env BLOOD_TEST_DONE="$RETAIN/new.done" ./report "$id" > new.out 2> new.err || rc=$?
[[ $rc == 77 && ! -s new.out && ! -s new.err ]]
"$jq" -ej '.choices[] | select(.observation.stop == "Skipped") | .observation.detail' "$work/native.json" > reason
perl -e 'local $/; my $reason = <>; print "BLOOD_TEST_SKIP1", pack("Q<Q<", 0, length($reason)), $reason' reason > expected.done
cmp expected.done new.done
echo 'Checked Skip cohort matches native observations and preserves exclusive marker and assertion fallback behavior.'
