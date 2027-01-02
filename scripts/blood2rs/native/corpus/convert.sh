#!/usr/bin/env bash
# Run under heavy. Capture every native-converter attempt before reporting failures.
set -euo pipefail
if (( $# < 3 )); then
    echo 'usage: convert.sh NATIVE_CONVERTER PINNED_STD_SOURCE NEW_SCRATCH [PROGRAM ...]' >&2
    exit 2
fi
converter=$(realpath "$1")
std=$(realpath "$2")
scratch=$3
shift 3
corpus=$(cd "$(dirname "$0")" && pwd -P)
if (( $# == 0 )); then
    set -- "$corpus"/[0-9][0-9]-*
    set -- "${@##*/}"
fi
for name in "$@"; do
    [[ $name =~ ^[0-9][0-9]-[a-z0-9-]+$ && -f $corpus/$name/package.blood ]] || {
        printf 'unknown corpus program: %s\n' "$name" >&2
        exit 2
    }
done
mkdir "$scratch"
work=$(realpath "$scratch")
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp" BLOOD_OFFLINE=1
mkdir "$TMPDIR" "$work/bin"
converted=0
passed=0
failed=0
for name in "$@"; do
    fixture=$corpus/$name
    case_root=$work/$name
    project=$case_root/project
    mkdir -p "$project/app"
    for input in "$fixture/"*; do
        if [[ -f $input ]]; then cp "$input" "$project/app/"; fi
    done
    cp -R "$std" "$project/std"
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n' > "$project/workspace.blood"
    git -C "$project" init -q
    entry=$(awk -F '"' '/^[[:space:]]*entry:[[:space:]]*"/ {print $2}' "$fixture/package.blood")
    if [[ ! $entry =~ ^[a-zA-Z0-9_]+(\.[a-zA-Z0-9_]+)+$ ]]; then
        printf 'invalid corpus entry in %s\n' "$fixture/package.blood" >&2
        exit 2
    fi
    out=$case_root/converted
    if ! CARGO_TARGET_DIR="$out/target" "$converter" convert "$project" --route source --entry "$entry" --out "$out" --build > "$case_root/convert.log" 2>&1; then
        printf '%s: conversion failed (%s)\n' "$name" "$case_root/convert.log"
        failed=$((failed + 1))
        continue
    fi
    converted=$((converted + 1))
    ln -s "$out/target/debug/blood2rs-output" "$work/bin/$name"
    if B2R_CORPUS_IN_SLOT=1 B2R_CORPUS_WORK="$work" B2R_CORPUS_BINARIES="$work/bin" \
        "$corpus/replay.sh" check "$name" > "$case_root/replay.log" 2>&1; then
        passed=$((passed + 1))
        tail -n 3 "$case_root/replay.log"
    else
        printf '%s: oracle mismatch or execution failure (%s)\n' "$name" "$case_root/replay.log"
        failed=$((failed + 1))
    fi
done
printf 'Surface corpus: %s/%s converted, %s passed, %s failed\n' "$converted" "$#" "$passed" "$failed"
(( failed == 0 ))
