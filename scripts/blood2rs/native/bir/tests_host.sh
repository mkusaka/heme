#!/usr/bin/env bash
# Use a private copy of std so probes can exercise sealed intrinsics.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 || $# > 5 )); then echo 'usage: tests_host.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [memory|platform|trap|borrow|state|cells|argv|raw-slice|parts|atomic-cells|job|cell-io|guarded-free]' >&2; exit 2; fi
probe_args=()
case ${5:-memory} in
    memory) test_name=host_memory; want=26;;
    platform) test_name=host_platform; want=28;;
    trap) test_name=host_trap; want=101;;
    borrow) test_name=host_borrow; want=29;;
    state) test_name=host_state_tls; want=30;;
    cells) test_name=host_cells; want=32;;
    argv) test_name=host_argv; want=33; probe_args=(one 'two words');;
    raw-slice) test_name=host_raw_slice; want=34;;
    parts) test_name=host_parts; want=35;;
    atomic-cells) test_name=host_atomic_cells; want=36;;
    job) test_name=host_job_run; want=38;;
    cell-io) test_name=host_cell_io; want=39;;
    guarded-free) test_name=host_guarded_free; want=40;;
    *) echo 'unknown host test' >&2; exit 2;;
esac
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
cp "$here/tests/sealed-host/$test_name.blood" "$probe"
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
"$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
"$here/convert.sh" "$bir" bir-db probe.main rust
ref_rc=0 rs_rc=0
BLOOD_BACKTRACE=0 ./reference ${probe_args[@]+"${probe_args[@]}"} >ref.out 2>ref.err || ref_rc=$?
BLOOD_BACKTRACE=0 ./rust/program ${probe_args[@]+"${probe_args[@]}"} >rs.out 2>rs.err || rs_rc=$?
diff -u ref.out rs.out
diff -u ref.err rs.err
[[ $ref_rc == "$rs_rc" && $rs_rc == "$want" ]]
printf '%s: status %s and stdout/stderr match\n' "$test_name" "$rs_rc"

cp "$here/tests/sealed-host/host_state.blood" "$probe"
bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
if "$here/convert.sh" "$bir" bir-db probe.main refused > refusal.log 2>&1; then
    echo 'expected refusal: RtStateGet' >&2; exit 1
fi
grep -E 'std/host_bir_probe.blood:[0-9]+:[0-9]+.*RtStateGet.*needs native process-entry or arena state' refusal.log
[[ ! -e refused/program && ! -e refused/main.rs ]]
