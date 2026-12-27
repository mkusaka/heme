#!/bin/sh
# mir.sh CRATE_DIR PACKAGE OUT.mir [--bin NAME]: MIR of a crate without optimization, of its library unless --bin is given.
# CRATE_DIR may be the root of a workspace.
set -e
T=$(cd "$(dirname "$0")" && pwd); K=$(python3 "$T/../../paths.py" work)/ir/target; mkdir -p "$K"; O=$(pwd)/$(basename "$3"); case $3 in /*) O=$3;; esac; cd "$1"; export CARGO_TARGET_DIR=$K CARGO_BUILD_JOBS=2
F="$K/last.mir"; rm -f "$F"
cargo rustc -p "$2" ${4:---lib} $5 --profile dev -- "--emit=mir=$F" -Copt-level=0 -Coverflow-checks=on "--cfg=run_$(date +%s)" -Aunexpected_cfgs 2>&1 | grep -E '^error|Finished'
[ -s "$F" ] || { echo "nothing was built" >&2; exit 1; }
mv "$F" "$O"
