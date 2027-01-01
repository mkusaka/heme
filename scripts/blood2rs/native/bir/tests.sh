#!/usr/bin/env bash
# Each case checks actual native and generated execution (or refusal).
set -euo pipefail
if (( $# != 4 )); then echo 'usage: tests.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir "$TMPDIR"

fixture() {
    mkdir -p "$work/$1/src"
    cd "$work/$1"
    git init -q
    printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -R "$std" ./std
    if [[ $# == 1 ]]; then cp "$here/tests/$1.blood" src/probe.blood; fi
}

paired() {
    local ref_rc=0 rs_rc=0
    bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference"
    "$here/convert.sh" "$bir" "$PWD/bir-db" "${3-probe.main}" rust > rust.log 2>&1 || { tail -80 rust.log; return 1; }
    bir_step ./reference >ref.out 2>ref.err || ref_rc=$?
    bir_step ./rust/program >rs.out 2>rs.err || rs_rc=$?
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
    [[ -z $(find rust -mindepth 1 -print -quit) ]]
}

fixture unit
paired unit 0 ''
if RUSTC=/usr/bin/false "$here/convert.sh" "$bir" "$PWD/bir-db" '' rust-build-failed > rust-build-failed.log 2>&1; then
    echo 'expected Rust compiler failure' >&2
    exit 1
fi
grep -F 'Rust program for probe.main' rust-build-failed.log
[[ -z $(find rust-build-failed -mindepth 1 -print -quit) ]]
fixture arithmetic
paired arithmetic 45
fixture generic
paired generic 7
"$here/inventory.sh" "$bir" "$PWD/bir-db" '' inventory fragment > inventory.log 2>&1 || { tail -80 inventory.log; exit 1; }
jq -e '.entry_linked_ready and .linked_ready > 0' inventory/coverage.json
[[ -s inventory/libblood_fragment.rlib ]]
fixture constants
paired constants 19
refusal aggregate 'Rust lowering has no rule for BIR type a tuple'

# Make a single checked program large enough for calls to cross generated modules.
fixture sharded generated
count=384
expected=0
{
    printf 'namespace probe;\n'
    for ((i=0; i<count; i++)); do
        printf 'fn mix%d(x: u64) -> u64 { (x ^ %du64) + 1u64 }\n' "$i" "$i"
    done
    printf 'pub fn main() -> u8 {\n    let x = 0u64\n'
    for ((i=0; i<count; i++)); do
        printf '    x = mix%d(x)\n' "$i"
        expected=$(( (expected ^ i) + 1 ))
    done
    printf '    (x & 255u64).to_u8()\n}\n'
} > src/probe.blood
paired sharded "$(( expected & 255 ))"
[[ -s rust/main.rs.unit_0.rs && -s rust/main.rs.unit_1.rs ]]
