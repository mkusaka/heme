#!/usr/bin/env bash
# The actual std.rt charge helpers are visible only inside the private std fixture.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then
    echo 'usage: tests_runtime_budgets.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_BACKTRACE=0

paired_budget() (
    local name=$1 expected=$2 diagnostic=$3
    export BLOOD_CACHE_DIR="$work/$name-cache" TMPDIR="$work/$name-tmp"
    mkdir -p "$TMPDIR" "$work/$name/src"
    cd "$work/$name"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.%s() }\n' "$name" > src/probe.blood
    cp -R "$std" ./std
    cp "$here/tests/sealed-budgets/deadlines.blood" std/bir_deadline_probe.blood
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    "$here/convert.sh" "$bir" bir-db probe.main rust > conversion.log 2>&1 || { tail -40 conversion.log; return 1; }
    local ref=0 rs=0
    bir_step ./reference > ref.stdout 2> ref.stderr || ref=$?
    bir_step ./rust/program > rust.stdout 2> rust.stderr || rs=$?
    diff -u ref.stdout rust.stdout
    diff -u ref.stderr rust.stderr
    [[ $ref == "$expected" && $rs == "$expected" ]]
    if [[ -n $diagnostic ]]; then grep -F "$diagnostic" ref.stderr; fi
    printf '%s: matching status %s and stdout/stderr\n' "$name" "$rs"
)

paired_budget nested_deadlines 35 ''
paired_budget exhausted_heap 101 'heap_budget_exceeded'
paired_budget exhausted_copies 101 'buffer_copy_budget_exceeded'
paired_budget exhausted_steps_before_charges 101 'step_budget_exceeded in std.rt.bir_step_before_charge'
