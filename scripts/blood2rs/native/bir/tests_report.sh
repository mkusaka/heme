#!/usr/bin/env bash
# Compare ordinary, named-failure, and refused report-mode test selections.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
if (( $# != 4 )); then
    echo 'usage: tests_report.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
mkdir -p "$work/work/src" "$work/tmp" "$work/cache" "$work/packages" "$work/objects"
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/packages" BLOOD_OBJ_CACHE="$work/objects" TMPDIR="$work/tmp"
export BLOOD_BACKTRACE=0 BLOOD_STD_STORE=0
unset BLOOD_RT_NOCACHE BLOOD_NO_VERDICT_CACHE BLOOD_TEST_COHORT BLOOD_B2R_TEST_AUDIT_DIR BLOOD_B2R_TEST_BUILD
unset BLOOD_B2R_REPORT_SHARED_ONLY BLOOD_B2R_REPORT_PREFLIGHT REPORT_TEST_RETAIN_BINARY BLOOD_BIR_REPORT_OPT_LEVEL
unset REPORT_TEST_FALSE_SUCCESS REPORT_TEST_LINK_EXECUTABLE
cd "$work/work"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe" }\n' > package.blood
cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
cp "$here"/tests/report/*_tests.blood src/
shasum -a 256 src/*_tests.blood > "$work/source.sha256"
jq=${JQ:-jq}
run_report() {
    local mode=$1 expected=$2 label=$3 exe=$4 file=$5 rc=0 builder= backend=llvm
    shift 5
    if [[ $mode == rust ]]; then builder="$here/build-test-report.sh"; fi
    if [[ $mode == bad-builder ]]; then builder="$work/refuse-build"; backend=; fi
    if [[ $mode == cohort ]]; then builder="$work/count-cohort-build"; fi
    bir_step env BLOOD_DEV_BACKEND="$backend" BLOOD_B2R_TEST_BUILD="$builder" \
        "$exe" --json --db "$work/db" test --offline --timeout 30 "$file" "$@" \
        > "$work/$label.json" 2> "$work/$label.stderr" || rc=$?
    if [[ $rc != "$expected" || -s $work/$label.stderr ]]; then
        printf '%s: expected status %s and empty driver stderr, got %s; see %s\n' "$label" "$expected" "$rc" "$work" >&2
        return 1
    fi
}
projection() {
    "$jq" -esS --argjson expected "$2" --argjson failures "$3" '
        select(length == 1) | .[0] | select(
            .picked == $expected and .executed == $expected and .cached == 0 and .refused == 0 and
            .failed == $failures and .passed == ($expected - $failures) and .skipped == 0 and
            .picked == (.choices | length) and .picked == ([.choices[].id] | unique | length) and
            all(.choices[]; .limit_ms == 30000 and .engine == "native" and
                .observation.ran == 1 and .cached == false and .refusal == "")) |
        {target, scope, requested_engine, release, guard, sanitizer, ok, exit_code,
            picked, executed, passed, failed, skipped, refused, cached,
            choices: (.choices | sort_by(.id, .name, .path))}
    ' "$work/$1.json" > "$work/$1.verdict.json"
}
native_cache() (
    cd "$work/db"
    find k2-runs k2-verdicts -type f ! -name '*.lock' -print | LC_ALL=C sort |
        while IFS= read -r path; do shasum -a 256 "$path"; done
)
plain=src/plain_tests.blood
fallible=src/fallible_tests.blood
run_report native 0 native-pass "$blood" "$plain"
run_report native 0 native-recall "$blood" "$plain"
"$jq" -e '.picked == 2 and .cached == 2 and .executed == 0' "$work/native-recall.json" >/dev/null
native_cache > "$work/native-cache-before.sha256"
[[ -s $work/native-cache-before.sha256 ]]
run_report rust 0 rust-pass "$bir" "$plain"
native_cache > "$work/native-cache-after.sha256"
diff -u "$work/native-cache-before.sha256" "$work/native-cache-after.sha256"
projection native-pass 2 0
projection rust-pass 2 0
diff -u "$work/native-pass.verdict.json" "$work/rust-pass.verdict.json"
run_report native 1 native-fail "$blood" "$fallible"
run_report rust 1 rust-fail "$bir" "$fallible"
projection native-fail 1 1
projection rust-fail 1 1
diff -u "$work/native-fail.verdict.json" "$work/rust-fail.verdict.json"
"$jq" -e 'all(.choices[]; .observation.stop == "Failed" and
    (.observation.detail | contains("test probe.report returns a typed failure returned error probe.ReportRejected (tag 1)")))' "$work/rust-fail.json" >/dev/null
scalar_checks=src/scalar_checks_tests.blood
run_report native 1 native-scalar-checks "$blood" "$scalar_checks"
run_report rust 1 rust-scalar-checks "$bir" "$scalar_checks"
projection native-scalar-checks 3 2
projection rust-scalar-checks 3 2
# The checked cone records build provenance, not the observed failure arm.
# Keep it separately and compare every other per-case field without filtering.
for engine in native rust; do
    "$jq" -S '.choices |= map(del(.cone))' "$work/$engine-scalar-checks.verdict.json" > "$work/$engine-scalar-checks.behavior.json"
    "$jq" -S '[.choices[] | {id, cone}]' "$work/$engine-scalar-checks.verdict.json" > "$work/$engine-scalar-checks.cones.json"
done
diff -u "$work/native-scalar-checks.behavior.json" "$work/rust-scalar-checks.behavior.json"
"$jq" -e '[.choices[].observation.detail | split("\n")[-2] // ""] |
    index("13 != 17") != null and index("29 != 31") != null' "$work/rust-scalar-checks.json" >/dev/null
printf '#!/bin/sh\necho intentional-report-build-refusal >&2\nexit 42\n' > "$work/refuse-build"
chmod +x "$work/refuse-build"
owned=src/owned_tests.blood
run_report native 1 native-owned "$blood" "$owned"
run_report rust 1 rust-owned "$bir" "$owned"
projection native-owned 1 1
projection rust-owned 1 1
diff -u "$work/native-owned.verdict.json" "$work/rust-owned.verdict.json"
"$jq" -e 'all(.choices[]; .observation.stop == "Failed" and
    (.observation.detail | contains("test probe.report returns an owning typed failure returned error probe.ReportOwnedRejected (tag 1)")))' "$work/rust-owned.json" >/dev/null
native_cache > "$work/native-cache-before-refusal.sha256"
run_report bad-builder 2 rust-refusal "$bir" "$plain"
native_cache > "$work/native-cache-after-refusal.sha256"
diff -u "$work/native-cache-before-refusal.sha256" "$work/native-cache-after-refusal.sha256"
"$jq" -e '.picked == 2 and .refused == 2 and .executed == 0 and .cached == 0 and
    all(.choices[]; (.refusal | contains("intentional-report-build-refusal")))' "$work/rust-refusal.json" >/dev/null
run_report native 0 native-still-recalls "$blood" "$plain"
"$jq" -e '.picked == 2 and .cached == 2 and .executed == 0' "$work/native-still-recalls.json" >/dev/null
cat > "$work/count-cohort-build" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
kind=$(basename "$2")
printf '%s\n' "$kind" >> "$REPORT_TEST_BUILDS"
if [[ ${REPORT_TEST_REFUSE_COHORT:-0} == 1 && $kind == cohort.bin ]]; then
    echo 'intentional cohort refusal' >&2
    exit 42
fi
if [[ -n ${REPORT_TEST_FALSE_SUCCESS:-} ]]; then
    case $REPORT_TEST_FALSE_SUCCESS in
        missing) ;;
        directory) mkdir "$2";;
        nonexec) printf '%s\n' data > "$2";;
        *) exit 99;;
    esac
    printf '%s\n' 'intentional helper false success' >&2
    exit 0
fi
if [[ ${REPORT_TEST_LINK_EXECUTABLE:-0} == 1 ]]; then
    "$REPORT_TEST_REAL_BUILDER" "$1" "$2.real"
    ln -s "${2##*/}.real" "$2"
else
    "$REPORT_TEST_REAL_BUILDER" "$@"
fi
if [[ -n ${REPORT_TEST_RETAIN_BINARY:-} ]]; then cp -p "$2" "$REPORT_TEST_RETAIN_BINARY"; fi
SH
chmod +x "$work/count-cohort-build"
export REPORT_TEST_REAL_BUILDER="$here/build-test-report.sh"
cohort=src/cohort_tests.blood
BLOOD_TEST_COHORT=0 run_report native 1 native-cohort "$blood" "$cohort"
BLOOD_TEST_COHORT=1 REPORT_TEST_BUILDS="$work/cohort.builds" run_report cohort 1 rust-cohort "$bir" "$cohort"
cmp -s "$work/cohort.builds" <(printf 'cohort.bin\n') || { echo 'expected exactly one Rust cohort build' >&2; exit 1; }
projection native-cohort 2 1
projection rust-cohort 2 1
diff -u "$work/native-cohort.verdict.json" "$work/rust-cohort.verdict.json"
BLOOD_TEST_COHORT=1 REPORT_TEST_REFUSE_COHORT=1 REPORT_TEST_BUILDS="$work/fallback.builds" \
    run_report cohort 1 rust-fallback "$bir" "$cohort"
cmp -s "$work/fallback.builds" <(printf 'cohort.bin\nselected.bin\nselected.bin\n') || {
    echo 'expected cohort refusal followed by two Rust singleton builds' >&2; exit 1;
}
projection rust-fallback 2 1
diff -u "$work/native-cohort.verdict.json" "$work/rust-fallback.verdict.json"
BLOOD_TEST_COHORT=0 BLOOD_NO_VERDICT_CACHE=1 run_report native 1 native-shared "$blood" "$cohort" "$fallible"
BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_BUILDS="$work/shared.builds" \
    REPORT_TEST_RETAIN_BINARY="$work/shared.bin" run_report cohort 1 rust-shared "$bir" "$cohort" "$fallible"
projection native-shared 3 2
projection rust-shared 3 2
diff -u "$work/native-shared.verdict.json" "$work/rust-shared.verdict.json"
cmp "$work/shared.builds" <(printf 'cohort.bin\n')
# Invoke the exact built cohort by identity, not by numeric slot. An ID from
# another valid selection in this workspace must not run any cohort member.
pass_id=$("$jq" -er '[.choices[] | select(.observation.stop == "Complete")] | select(length == 1) | .[0].id' "$work/rust-shared.json")
unselected_id=$("$jq" -er '.choices[0].id' "$work/native-pass.json")
"$jq" -e --arg id "$unselected_id" 'all(.choices[]; .id != $id)' "$work/rust-shared.json" >/dev/null
bir_step env BLOOD_TEST_DONE="$work/admitted.done" "$work/shared.bin" "$pass_id" \
    > "$work/admitted.stdout" 2> "$work/admitted.stderr"
cmp "$work/admitted.done" <(printf 'BLOOD_TEST_DONE1')
[[ ! -s $work/admitted.stdout && ! -s $work/admitted.stderr ]]
rc=0
bir_step env BLOOD_TEST_DONE="$work/unselected.done" "$work/shared.bin" "$unselected_id" \
    > "$work/unselected.stdout" 2> "$work/unselected.stderr" || rc=$?
[[ $rc == 2 && ! -e $work/unselected.done && ! -s $work/unselected.stdout ]]
cmp "$work/unselected.stderr" <(printf 'blood argument error: invalid CLI scalar literal\n')
BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_REFUSE_COHORT=1 REPORT_TEST_BUILDS="$work/shared-refusal.builds" \
    run_report cohort 2 rust-shared-refusal "$bir" "$cohort" "$fallible"
cmp "$work/shared-refusal.builds" <(printf 'cohort.bin\n')
"$jq" -e '.picked == 3 and .refused == 3 and .executed == 0 and .cached == 0 and
    all(.choices[]; (.refusal | contains("intentional cohort refusal")))' "$work/rust-shared-refusal.json" >/dev/null
BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_BUILDS="$work/one-root.builds" \
    run_report cohort 1 rust-one-root "$bir" "$fallible"
cmp "$work/one-root.builds" <(printf 'cohort.bin\n')
projection rust-one-root 1 1
diff -u "$work/native-fail.verdict.json" "$work/rust-one-root.verdict.json"
BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_REFUSE_COHORT=1 REPORT_TEST_BUILDS="$work/one-root-refusal.builds" \
    run_report cohort 2 rust-one-root-refusal "$bir" "$fallible"
cmp "$work/one-root-refusal.builds" <(printf 'cohort.bin\n')
"$jq" -e '.picked == 1 and .refused == 1 and .executed == 0 and .cached == 0 and
    (.choices[0].refusal | contains("intentional cohort refusal"))' "$work/rust-one-root-refusal.json" >/dev/null
for artifact in missing directory nonexec; do
    label="rust-false-success-$artifact"
    BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_FALSE_SUCCESS="$artifact" \
        REPORT_TEST_BUILDS="$work/$label.builds" run_report cohort 2 "$label" "$bir" "$cohort" "$fallible"
    cmp "$work/$label.builds" <(printf 'cohort.bin\n')
    "$jq" -e '.picked == 3 and .refused == 3 and .executed == 0 and .cached == 0 and all(.choices[];
        .observation == null and (.refusal | startswith("probe.") and
            endswith(": Rust report build helper returned success without an executable: intentional helper false success\n")))' \
        "$work/$label.json" >/dev/null
done
BLOOD_TEST_COHORT=1 BLOOD_B2R_REPORT_SHARED_ONLY=1 REPORT_TEST_LINK_EXECUTABLE=1 \
    REPORT_TEST_BUILDS="$work/linked-executable.builds" run_report cohort 1 rust-linked-executable "$bir" "$fallible"
cmp "$work/linked-executable.builds" <(printf 'cohort.bin\n')
projection rust-linked-executable 1 1
diff -u "$work/native-fail.verdict.json" "$work/rust-linked-executable.verdict.json"
BLOOD_BIR_REPORT_OPT_LEVEL=1 run_report rust 1 rust-o1 "$bir" "$fallible"
projection rust-o1 1 1
diff -u "$work/native-fail.verdict.json" "$work/rust-o1.verdict.json"
BLOOD_BIR_REPORT_OPT_LEVEL=invalid run_report rust 2 rust-invalid-opt "$bir" "$fallible"
"$jq" -e '.picked == 1 and .refused == 1 and .executed == 0 and .cached == 0 and
    .choices[0].observation == null and
    (.choices[0].refusal | contains("BLOOD_BIR_REPORT_OPT_LEVEL must be 0, 1, 2, 3, s, or z"))' \
    "$work/rust-invalid-opt.json" >/dev/null
shasum -a 256 -c "$work/source.sha256"
echo 'Rust reports match ordinary, named-failure, cohort, and singleton-fallback observations; shared-only groups preserve build refusals; native cache unchanged'
