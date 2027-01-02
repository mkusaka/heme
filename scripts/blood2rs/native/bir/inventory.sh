#!/usr/bin/env bash
# Inspect every closed unit; optionally compile the maximal supported library fragment.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 || $# > 5 )) || [[ ${5:-audit} != audit && ${5:-audit} != fragment ]]; then
    echo 'usage: inventory.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY [audit|fragment]' >&2; exit 2
fi
bir=$(realpath "$1")
db=$2
entry=$3
out=$4
mkdir "$out"
mode=${5:-audit}
set --
if [[ -n $entry ]]; then set -- "$entry"; fi
if [[ $mode == fragment ]]; then
    bir_step env BLOOD_B2R_EMIT_RUST=fragment "$bir" build --offline --emit-ir --db "$db" -o "$out/fragment.rs" "$@"
    mv "$out/fragment.rs.coverage.json" "$out/coverage.json"
    [[ -s "$out/fragment.rs" ]]
    linked=$("${JQ:-jq}" -er '.linked_ready | numbers' "$out/coverage.json")
    if [[ $linked != 0 && ! -s $out/fragment.rs.unit_0.rs ]]; then
        printf '%s: fragment coverage counts units but no Rust module was emitted\n' "$out" >&2
        exit 1
    fi
    bir_runtime_rlib "$out/librt.rlib"
    bir_step "${RUSTC:-rustc}" --crate-name blood_fragment --crate-type=rlib --edition=2024 -D unsafe-code \
        --extern "rt=$out/librt.rlib" "$out/fragment.rs" -o "$out/libblood_fragment.rlib"
    [[ -s "$out/libblood_fragment.rlib" ]]
else
    bir_step env BLOOD_B2R_EMIT_RUST=audit "$bir" build --offline --emit-ir --db "$db" -o "$out/coverage.json" "$@"
fi
[[ -f "$out/coverage.json" && -s "$out/coverage.json" ]]
"${JQ:-jq}" '{entry, target, units, local_ready, linked_ready, entry_linked_ready}, (.blockers | sort_by(-.only, -.units, .key)[] | [.key, .units, .only])' -c "$out/coverage.json"
