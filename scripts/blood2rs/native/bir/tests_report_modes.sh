#!/usr/bin/env bash
# Check that unsupported execution modes never invoke the Rust build helper.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then
    echo 'usage: tests_report_modes.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
mkdir -p "$work"/{project/src,home,tmp,cache,packages,objects}
child_home=(env "HOME=$work/home" "CFFIXED_USER_HOME=$work/home" "TMPDIR=$work/tmp")
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/packages" BLOOD_OBJ_CACHE="$work/objects"
export BLOOD_BACKTRACE=0 BLOOD_STD_STORE=0 BLOOD_NO_VERDICT_CACHE=1
unset BLOOD_B2R_TEST_AUDIT_DIR BLOOD_B2R_TEST_BUILD BLOOD_B2R_REPORT_SHARED_ONLY BLOOD_TEST_COHORT
cd "$work/project"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe" }\n' > package.blood
cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
printf 'namespace probe;\ntest "seeded"(seed: u64) { assert seed < 100 }\n' > src/modes_tests.blood
printf '#!/bin/sh\n: > "$REPORT_MODE_BUILD_ATTEMPT"\nexit 42\n' > "$work/refuse-builder"
chmod +x "$work/refuse-builder"
export REPORT_MODE_BUILD_ATTEMPT="$work/build-attempt"
for mode in seed seeds; do
    case $mode in seed) value=2; runs=1;; seeds) value=2:4; runs=4;; esac
    args=(test --offline --engine native --timeout probe.seeded=30 "--$mode" "$value" probe.seeded)
    BLOOD_DEV_BACKEND=llvm bir_step "${child_home[@]}" "$blood" --json --db "$work/native-db" "${args[@]}" \
        > "$work/native.$mode.json" 2> "$work/native.$mode.err" || {
        echo "native $mode did not run; see $work/native.$mode.json" >&2; exit 1;
    }
    [[ ! -s $work/native.$mode.err ]]
    jq -e --argjson runs "$runs" '.picked == 1 and .executed == 1 and .passed == 1 and
        .cached == 0 and .refused == 0 and .choices[0].limit_ms == 30000 and
        .choices[0].observation.ran == $runs and .choices[0].observation.stop == "Complete"' "$work/native.$mode.json" >/dev/null
    for lane in singleton cohort shared; do
        cohort=1; shared=0
        case $lane in singleton) cohort=0;; shared) shared=1;; esac
        result="$work/rust.$mode.$lane"
        rc=0
        BLOOD_DEV_BACKEND= BLOOD_B2R_TEST_BUILD="$work/refuse-builder" BLOOD_TEST_COHORT="$cohort" \
            BLOOD_B2R_REPORT_SHARED_ONLY="$shared" bir_step "${child_home[@]}" "$bir" --json --db "$work/rust-db" "${args[@]}" \
            > "$result.json" 2> "$result.err" || rc=$?
        [[ $rc == 2 && ! -s $result.err && ! -e $REPORT_MODE_BUILD_ATTEMPT ]] || {
            echo "unexpected Rust report outcome; see $result.json" >&2; exit 1;
        }
        jq -e '.exit_code == 2 and .picked == 1 and .executed == 0 and .refused == 1 and .cached == 0 and
            .choices[0].observation == null and .choices[0].name == "probe.seeded" and
            (.choices[0].refusal | startswith("src/modes_tests.blood: Rust BIR report") and contains("without seed"))' \
            "$result.json" >/dev/null
    done
done
printf '%s\n' 'Native seed and seed range execute; all six Rust report modes refuse before the build helper.'
