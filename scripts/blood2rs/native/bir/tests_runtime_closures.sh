#!/usr/bin/env bash
# A compiler-runtime intrinsic fixture belongs to the std package, not an
# ordinary client. Add fixture files only to a private copy of pinned std.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
if (( $# < 4 || $# > 5 )); then echo 'usage: tests_runtime_closures.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [jobs|mask|run|text]' >&2; exit 2; fi
mode=${5:-jobs}
case $mode in
    jobs) fixture=job_parts; entry=bir_job_probe; status=21;;
    mask) fixture=unwind_mask; entry=bir_unwind_mask_probe; status=2;;
    run) fixture=job_run; entry=bir_job_run_probe; status=11;;
    text) fixture=job_text_capture; entry=bir_job_text_probe; status=114;;
    *) echo "unknown runtime closure probe: $mode" >&2; exit 2;;
esac
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
cd "$work"
git init -q
cp -R "$std" std
printf '%s\n' 'Workspace { members: ["std"] }' > workspace.blood
cp "$here/tests/runtime_closures/$fixture.blood" "std/rt/$entry.blood"
export BLOOD_BACKTRACE=0
bir_step "$blood" build --offline --dev --db ref-db "std.rt.$entry" -o reference
"$here/convert.sh" "$bir" bir-db "std.rt.$entry" rust
ref=0
rs=0
bir_step ./reference > ref.out 2> ref.err || ref=$?
bir_step ./rust/program > rs.out 2> rs.err || rs=$?
diff -u ref.out rs.out
diff -u ref.err rs.err
[[ $ref == "$status" && $rs == "$status" ]]
printf '%s: native and Rust status %s; stdout/stderr match\n' "$mode" "$status"
if [[ $mode != jobs ]]; then exit 0; fi

cp "$here/tests/runtime_closures/job_parts_bad_type.blood" std/rt/bir_job_bad_probe.blood
if bir_step "$blood" build --offline --dev --db bad-ref-db std.rt.bir_job_bad_probe -o bad-reference > bad-ref.log 2>&1; then
    echo 'expected native rejection for the non-unit job' >&2; exit 1
fi
if "$here/convert.sh" "$bir" bad-bir-db std.rt.bir_job_bad_probe bad-rust > bad-rust.log 2>&1; then
    echo 'expected conversion rejection for the non-unit job' >&2; exit 1
fi
grep -F 'std/rt/bir_job_bad_probe.blood:' bad-ref.log | grep -F 'expected `()`, found `u8`'
grep -F 'std/rt/bir_job_bad_probe.blood:' bad-rust.log | grep -F 'expected `()`, found `u8`'
[[ ! -d bad-rust || -z $(find bad-rust -mindepth 1 -print -quit) ]]
