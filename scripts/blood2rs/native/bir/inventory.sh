#!/usr/bin/env bash
# Inspect every closed unit; optionally compile the maximal supported library fragment.
set -euo pipefail
if (( $# < 4 || $# > 5 )) || [[ ${5:-audit} != audit && ${5:-audit} != fragment ]]; then
    echo 'usage: inventory.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY [audit|fragment]' >&2; exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
bir=$(realpath "$1")
db=$2
entry=$3
out=$4
mkdir "$out"
BLOOD_B2R_EMIT_RUST=audit "$bir" build --offline --emit-ir --db "$db" "$entry" -o "$out/coverage.json"
[[ -f "$out/coverage.json" && -s "$out/coverage.json" ]]
if [[ ${5:-audit} == fragment ]]; then
    BLOOD_B2R_EMIT_RUST=fragment "$bir" build --offline --emit-ir --db "$db" "$entry" -o "$out/fragment.rs"
    "${RUSTC:-rustc}" --crate-name rt --crate-type=rlib --edition=2024 "$here/rt/lib.rs" -o "$out/librt.rlib"
    "${RUSTC:-rustc}" --crate-name blood_fragment --crate-type=rlib --edition=2024 -D unsafe-code \
        --extern "rt=$out/librt.rlib" "$out/fragment.rs" -o "$out/libblood_fragment.rlib"
fi
"${JQ:-jq}" '{entry, target, units, local_ready, linked_ready, entry_linked_ready}, (.blockers | sort_by(-.only, -.units, .key)[] | [.key, .units, .only])' -c "$out/coverage.json"
