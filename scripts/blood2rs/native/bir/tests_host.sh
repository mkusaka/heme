#!/usr/bin/env bash
# Run through heavy. Use a private copy of std so probes can exercise sealed intrinsics.
set -euo pipefail
if (( $# != 4 )); then echo 'usage: tests_host.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH' >&2; exit 2; fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir -p "$TMPDIR" "$work/case/src"
cd "$work/case"
git init -q
printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.probe() }\n' > src/probe.blood
cp -R "$std" ./std
probe=std/host_bir_probe.blood
cp "$here/tests/host_memory.blood" "$probe"
"$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
"$here/convert.sh" "$bir" bir-db probe.main rust
ref_rc=0 rs_rc=0
./reference >ref.out 2>ref.err || ref_rc=$?
./rust/program >rs.out 2>rs.err || rs_rc=$?
diff -u ref.out rs.out
diff -u ref.err rs.err
[[ $ref_rc == "$rs_rc" && $rs_rc == 26 ]]
printf 'host_memory: status %s and stdout/stderr match\n' "$rs_rc"

cp "$here/tests/host_state.blood" "$probe"
"$blood" build --offline --dev --db ref-db probe.main -o reference
if "$here/convert.sh" "$bir" bir-db probe.main refused > refusal.log 2>&1; then
    echo 'expected refusal: RtStateGet' >&2; exit 1
fi
grep -E 'std/host_bir_probe.blood:[0-9]+:[0-9]+.*unsupported BIR op RtStateGet' refusal.log
[[ ! -e refused/program && ! -e refused/main.rs ]]
