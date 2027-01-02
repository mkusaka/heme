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
    if [[ ! -s $out/fragment.rs ]]; then
        printf '%s: missing or empty fragment source root\n' "$out" >&2
        exit 1
    fi
    linked=$("${JQ:-jq}" -er '.linked_ready | numbers' "$out/coverage.json")
    shopt -s nullglob
    sources=("$out/fragment.rs" "$out"/fragment.rs.unit_*.rs)
    if ! diff -u \
        <(awk -F '"' '/^#\[path = "fragment\.rs\.unit_[0-9]+\.rs"\]$/ { print $2 }' "$out/fragment.rs" | LC_ALL=C sort) \
        <(for source in "$out"/fragment.rs.unit_*.rs; do printf '%s\n' "${source##*/}"; done | LC_ALL=C sort); then
        printf '%s: fragment module declarations differ from emitted shards\n' "$out" >&2
        exit 1
    fi
    bodies=$(awk '
        /^pub\(crate\) fn f_[0-9]+_/ {
            split($3, name, "_")
            if (seen[name[2]]++) {
                print FILENAME ": duplicate emitted BIR row " name[2] > "/dev/stderr"
                duplicate = 1
            }
            bodies++
        }
        END { if (duplicate) exit 1; print bodies + 0 }
    ' "${sources[@]}")
    if [[ $bodies != "$linked" ]]; then
        printf '%s: fragment emitted %s bodies but coverage reports %s\n' "$out" "$bodies" "$linked" >&2
        exit 1
    fi
    bir_runtime_rlib "$out/librt.rlib"
    bir_step "${RUSTC:-rustc}" --crate-name blood_fragment --crate-type=rlib --edition=2024 -D unsafe-code \
        --extern "rt=$out/librt.rlib" "$out/fragment.rs" -o "$out/libblood_fragment.rlib"
    if [[ ! -s $out/libblood_fragment.rlib ]]; then
        printf '%s: rustc did not produce a nonempty fragment library\n' "$out" >&2
        exit 1
    fi
    source_bytes=$(wc -c "${sources[@]}" | awk 'END {print $1}')
    rlib_bytes=$(wc -c < "$out/libblood_fragment.rlib" | awk '{print $1}')
    "${JQ:-jq}" -n --argjson functions "$bodies" --argjson modules "$((${#sources[@]} - 1))" \
        --argjson source_bytes "$source_bytes" --argjson rlib_bytes "$rlib_bytes" \
        '{functions: $functions, modules: $modules, source_bytes: $source_bytes, rlib_bytes: $rlib_bytes}' \
        > "$out/fragment-metrics.json"
else
    bir_step env BLOOD_B2R_EMIT_RUST=audit "$bir" build --offline --emit-ir --db "$db" -o "$out/coverage.json" "$@"
fi
if [[ ! -f $out/coverage.json || ! -s $out/coverage.json ]]; then
    printf '%s: missing or empty coverage report\n' "$out" >&2
    exit 1
fi
"${JQ:-jq}" '{entry, target, units, local_ready, linked_ready, entry_linked_ready}, (.blockers | sort_by(-.only, -.units, .key)[] | [.key, .units, .only])' -c "$out/coverage.json"
