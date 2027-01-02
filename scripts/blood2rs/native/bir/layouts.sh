#!/usr/bin/env bash
# Check that rustc accepts the exact physical layouts of the whole closed type universe.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then echo 'usage: layouts.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY' >&2; exit 2; fi
bir=$(realpath "$1")
db=$2
entry=$3
out=$4
mkdir "$out"
set --
if [[ -n $entry ]]; then set -- "$entry"; fi
bir_step env BLOOD_B2R_EMIT_RUST=layouts "$bir" build --offline --emit-ir --db "$db" -o "$out/layouts.rs" "$@"
[[ -s "$out/layouts.rs" ]]
bir_runtime_rlib "$out/librt.rlib"
bir_step "${RUSTC:-rustc}" --crate-name blood_layouts --crate-type=rlib --edition=2024 -D unsafe-code \
    --extern "rt=$out/librt.rlib" "$out/layouts.rs" -o "$out/libblood_layouts.rlib"
