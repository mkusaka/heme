#!/usr/bin/env bash
# Exercise sealed numeric intrinsics without adding them to the public fixture namespace.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then
    echo 'usage: tests_runtime_values.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir -p "$TMPDIR" "$work/case/src"
cd "$work/case"
git init -q
printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.probe() }\n' > src/probe.blood
cp -R "$std" ./std
cp "$here/tests/sealed-values/lane_bits.blood" std/bir_lane_probe.blood
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/convert.sh" "$bir" bir-db probe.main rust > conversion.log 2>&1 || { tail -40 conversion.log; exit 1; }
ref=0 rs=0
bir_step ./reference > ref.stdout 2> ref.stderr || ref=$?
bir_step ./rust/program > rust.stdout 2> rust.stderr || rs=$?
diff -u ref.stdout rust.stdout
diff -u ref.stderr rust.stderr
[[ $ref == 47 && $rs == 47 ]]
printf 'sealed lane bits: matching status %s and stdout/stderr\n' "$rs"
