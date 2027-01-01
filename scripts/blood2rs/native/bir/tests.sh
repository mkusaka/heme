#!/usr/bin/env bash
# Set BLOOD_BIR_HEAVY on a shared host. Each case checks execution or refusal.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then echo 'usage: tests.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir "$TMPDIR"

fixture() {
    mkdir -p "$work/$1/src"
    cd "$work/$1"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
    cp "$here/tests/$1.blood" src/probe.blood
}

paired() {
    local ref_rc=0 rs_rc=0
    fixture "$1"
    bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference"
    "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1 || { tail -80 rust.log; return 1; }
    # Native crash backtraces include process-specific instruction addresses.
    BLOOD_BACKTRACE=0 bir_step ./reference >ref.out 2>ref.err || ref_rc=$?
    BLOOD_BACKTRACE=0 bir_step ./rust/program >rs.out 2>rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    [[ $ref_rc == "$rs_rc" && $rs_rc == "$2" ]]
    printf '%s: status %s and stdout/stderr match\n' "$1" "$rs_rc"
}

refusal() {
    fixture "$1"
    bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference"
    if "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1; then
        echo "expected refusal: $1" >&2; return 1
    fi
    grep -F "$2" rust.log
    grep -F 'src/probe.blood:' rust.log
    [[ ! -e rust/program && ! -e rust/main.rs ]]
}

entry_refusal() {
    fixture "$1"
    if bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference" > ref.log 2>&1; then
        echo "expected native entry refusal: $1" >&2; return 1
    fi
    if "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1; then
        echo "expected Rust entry refusal: $1" >&2; return 1
    fi
    grep -F 'program entry takes no parameters' ref.log
    grep -F "$2" rust.log
    grep -F 'src/probe.blood:' rust.log
    [[ ! -e rust/program && ! -e rust/main.rs ]]
}

paired unit 0
paired arithmetic 45
paired generic 7
paired constants 19
paired linked_service 24
paired trap_division 101
paired trap_overflow 101
paired trap_requires 101
paired trap_ensures 101
refusal aggregate 'Rust lowering has no rule for BIR type a tuple'
refusal call_inout 'inout call argument requires a typed place address'
entry_refusal entry_param "program parameters: a program's entry takes none"
