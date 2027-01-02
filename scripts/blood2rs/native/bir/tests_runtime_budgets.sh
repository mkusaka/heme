#!/usr/bin/env bash
# Test actual sealed runtime charges and, optionally, generated cell allocation.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 || $# > 5 )); then
    echo 'usage: tests_runtime_budgets.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [sealed|cells|all]' >&2
    exit 2
fi
mode=${5:-sealed}
case $mode in
    sealed|cells|all) ;;
    *) echo "unknown budget fixture group: $mode" >&2; exit 2 ;;
esac
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_BACKTRACE=0

paired_budget() (
    local name=$1 expected=$2 diagnostic=$3 fixture=${4:-}
    export BLOOD_CACHE_DIR="$work/$name-cache" TMPDIR="$work/$name-tmp"
    mkdir -p "$TMPDIR" "$work/$name/src"
    cd "$work/$name"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
    if [[ -n $fixture ]]; then
        cp "$fixture" src/probe.blood
    else
        printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.%s() }\n' "$name" > src/probe.blood
        cp "$here/tests/sealed-budgets/deadlines.blood" std/bir_deadline_probe.blood
    fi
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main rust > conversion.log 2>&1 || { tail -40 conversion.log; return 1; }
    local ref=0 rs=0
    bir_step ./reference > ref.stdout 2> ref.stderr || ref=$?
    bir_step ./rust/program > rust.stdout 2> rust.stderr || rs=$?
    diff -u ref.stdout rust.stdout
    diff -u ref.stderr rust.stderr
    [[ $ref == "$expected" && $rs == "$expected" ]]
    if [[ -n $diagnostic ]]; then grep -F "$diagnostic" ref.stderr; fi
    if [[ -n $fixture ]]; then
        grep -Fq 'rt::recursive_cell::alloc' rust/*.rs
        grep -Fq 'TlsWord::HeapDeadline.set' rust/*.rs
    fi
    printf '%s: matching status %s and stdout/stderr\n' "$name" "$rs"
)

if [[ $mode != cells ]]; then
    paired_budget nested_deadlines 35 ''
    paired_budget exhausted_heap 101 'heap_budget_exceeded'
    paired_budget exhausted_copies 101 'buffer_copy_budget_exceeded'
    paired_budget exhausted_steps_before_charges 101 'step_budget_exceeded in std.rt.bir_step_before_charge'
fi
if [[ $mode != sealed ]]; then
    cells="$here/tests/recursive-budgets"
    paired_budget construct_nested 59 '' "$cells/construct_nested.blood"
    paired_budget construct_exhausted 101 'heap_budget_exceeded in probe:probe.prepend' "$cells/construct_exhausted.blood"
fi
