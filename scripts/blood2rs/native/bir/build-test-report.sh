#!/bin/bash
# Build the generated report in the selected test's private runner scratch.
# The calling blood test process owns the shared heavy slot.
set -euo pipefail
if (( $# != 2 )); then echo 'usage: build-test-report.sh EMITTED_MAIN_RS RESULT_BINARY' >&2; exit 2; fi
# This changes Rust code generation, not Blood's selected test plan or deadline.
opt_flags=()
if [[ ${BLOOD_BIR_REPORT_OPT_LEVEL+x} ]]; then
    case $BLOOD_BIR_REPORT_OPT_LEVEL in
        0|1|2|3|s|z)
            # Keep rustc's unoptimized debug and overflow checks under optimization.
            opt_flags=(-C "opt-level=$BLOOD_BIR_REPORT_OPT_LEVEL" -C debug-assertions=yes -C overflow-checks=yes);;
        *) echo 'BLOOD_BIR_REPORT_OPT_LEVEL must be 0, 1, 2, 3, s, or z' >&2; exit 2;;
    esac
fi
here=$(cd "$(dirname "$0")" && pwd)
root=$1
bin=$2
runtime=$(dirname "$root")/libblood_bir_rt.rlib
pending=$bin.pending
trap 'rm -f -- "$pending"' EXIT
jq=${JQ:-jq}
test -s "$root"
"$jq" -ej '
    def arg: if (type == "string") and (index("\u0000") == null) then ., "\u0000"
             else error("invalid native link argument") end;
    (.linker | arg), (.macos_deployment_target | arg), (.macos_sdk_root | arg), (.args[] | arg)
' "$root.native.json" > "$root.link-args"
flags=()
{
    IFS= read -r -d '' linker
    IFS= read -r -d '' deployment
    IFS= read -r -d '' sdk
    if [[ -n $linker ]]; then flags+=(-C "linker=$linker"); fi
    while IFS= read -r -d '' arg; do flags+=(-C "link-arg=$arg"); done
} < "$root.link-args"
if [[ -n $deployment ]]; then export MACOSX_DEPLOYMENT_TARGET="$deployment"; fi
if [[ -n $sdk ]]; then export SDKROOT="$sdk"; fi
"${RUSTC:-rustc}" --crate-name rt --crate-type rlib --edition=2024 \
    ${opt_flags[@]+"${opt_flags[@]}"} "$here/rt/src/lib.rs" -o "$runtime"
"${RUSTC:-rustc}" --crate-name blood_test_report --edition=2024 -D unsafe-code --extern "rt=$runtime" \
    ${opt_flags[@]+"${opt_flags[@]}"} ${flags[@]+"${flags[@]}"} "$root" -o "$pending"
test -x "$pending"
mv "$pending" "$bin"
