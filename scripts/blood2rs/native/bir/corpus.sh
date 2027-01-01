#!/usr/bin/env bash
# Keep all results so one refusal cannot hide the rest of the corpus.
set -euo pipefail
if (( $# < 3 )); then
    echo 'usage: corpus.sh BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [PROGRAM ...]' >&2
    exit 2
fi
bir=$(realpath "$1")
std=$(realpath "$2")
scratch=$3
shift 3
here=$(cd "$(dirname "$0")" && pwd -P)
corpus=$here/../corpus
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
export BLOOD_CACHE_DIR="$work/cache" TMPDIR="$work/tmp"
mkdir "$TMPDIR" "$work/bin"
replay_in_slot=1
if [[ -n ${BLOOD_BIR_HEAVY:-} ]]; then
    export B2R_HEAVY="$BLOOD_BIR_HEAVY"
    replay_in_slot=0
fi
converted=0
passed=0
failed=0
for name in "$@"; do
    fixture=$corpus/$name
    build=$work/$name
    mkdir "$build"
    for input in "$fixture/"*; do
        if [[ -f $input ]]; then cp "$input" "$build/"; fi
    done
    cp -R "$std" "$build/std"
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > "$build/workspace.blood"
    git -C "$build" init -q
    if ! (cd "$build" && "$here/convert.sh" "$bir" "$build/db" '' "$build/rust") > "$build/convert.log" 2>&1; then
        printf '%s: conversion failed (%s)\n' "$name" "$build/convert.log"
        failed=$((failed + 1))
        continue
    fi
    converted=$((converted + 1))
    ln -s "$build/rust/program" "$work/bin/$name"
    # reuse the checked-in oracle; never regenerate its expected streams here
    if B2R_CORPUS_IN_SLOT=$replay_in_slot B2R_CORPUS_WORK="$work" B2R_CORPUS_BINARIES="$work/bin" \
        "$corpus/replay.sh" check "$name" > "$build/replay.log" 2>&1; then
        passed=$((passed + 1))
        tail -n 3 "$build/replay.log"
    else
        printf '%s: oracle mismatch or execution failure (%s)\n' "$name" "$build/replay.log"
        failed=$((failed + 1))
    fi
done
printf 'BIR corpus: %s/%s converted, %s passed, %s failed\n' "$converted" "$#" "$passed" "$failed"
(( failed == 0 ))
