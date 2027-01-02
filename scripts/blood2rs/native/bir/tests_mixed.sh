#!/usr/bin/env bash
# Exercise aggregate layout, a projected inout, text views and owned buffers together.
set -euo pipefail
if (( $# != 4 )); then
    echo 'usage: tests_mixed.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd -P)
source "$here/steps.sh"
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir -p "$work/workspace/src" "$TMPDIR"
cd "$work/workspace"
git init -q
printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
cp -R "$std" std
cp "$here/tests/mixed.blood" src/probe.blood
bir_step "$blood" build --offline --dev --db "$work/native-db" probe.main -o "$work/reference"
ref_rc=0
rs_rc=0
bir_step "$work/reference" > "$work/ref.out" 2> "$work/ref.err" || ref_rc=$?
[[ $ref_rc == 41 ]]
"$here/convert.sh" "$bir" "$work/bir-db" '' "$work/rust"
bir_step "$work/rust/program" > "$work/rs.out" 2> "$work/rs.err" || rs_rc=$?
diff -u "$work/ref.out" "$work/rs.out"
diff -u "$work/ref.err" "$work/rs.err"
[[ $rs_rc == "$ref_rc" ]]
printf 'Mixed BIR probe: native and Rust status %s and streams match\n' "$rs_rc"
