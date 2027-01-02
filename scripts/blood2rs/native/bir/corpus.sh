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
front=${BLOOD_BIR_FRONT:-}
if [[ -n $front ]]; then
    front=$(realpath "$front")
    export BLOOD2RS_BIR="$bir"
    export BLOOD2RS_BIR_RT="${BLOOD2RS_BIR_RT:-$here/rt}"
fi
if (( $# == 0 )); then
    set -- "$corpus"/[0-9][0-9]-*
    set -- "${@##*/}"
fi
seen=$'\n'
for name in "$@"; do
    [[ $name =~ ^[0-9][0-9]-[a-z0-9-]+$ && -f $corpus/$name/package.blood ]] || {
        printf 'unknown corpus program: %s\n' "$name" >&2
        exit 2
    }
    if [[ $seen == *$'\n'"$name"$'\n'* ]]; then
        printf 'duplicate corpus program: %s\n' "$name" >&2
        exit 2
    fi
    seen+="$name"$'\n'
done
jobs=${BLOOD_BIR_CORPUS_JOBS:-1}
if [[ ! $jobs =~ ^[1-9][0-9]{0,2}$ ]]; then
    echo 'BLOOD_BIR_CORPUS_JOBS must be an integer from 1 to 999' >&2
    exit 2
fi
if (( jobs > 1 )) && [[ -z ${BLOOD_BIR_HEAVY:-} ]]; then
    echo 'parallel corpus runs require BLOOD_BIR_HEAVY' >&2
    exit 2
fi
mkdir "$scratch"
work=$(realpath "$scratch")
mkdir "$work/cache" "$work/tmp" "$work/bin"
replay_in_slot=1
if [[ -n ${BLOOD_BIR_HEAVY:-} ]]; then
    export B2R_HEAVY="$BLOOD_BIR_HEAVY"
    replay_in_slot=0
fi
run_case() (
    name=$1
    fixture=$corpus/$name
    build=$work/$name
    export BLOOD_CACHE_DIR="$work/cache/$name" TMPDIR="$work/tmp/$name"
    export BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$BLOOD_CACHE_DIR/pkgs}"
    export BLOOD_OBJ_CACHE="${BLOOD_OBJ_CACHE:-$BLOOD_CACHE_DIR/objs}"
    mkdir "$build" "$BLOOD_CACHE_DIR" "$TMPDIR"
    if [[ -n $front ]]; then
        # The fixtures use one literal entry field. This only supplies the
        # selector; the compiler still resolves and validates it.
        entry=$(awk -F '"' '/^[[:space:]]*entry:[[:space:]]*"[^"\\]+"/ {print $2}' "$fixture/package.blood")
        [[ $entry =~ ^[a-zA-Z_][a-zA-Z0-9_.]*$ ]]
        if ! (cd "$build" && "$front" convert "$fixture" --entry "$entry" --out "$build/rust" --build) > "$build/convert.log" 2>&1; then
            printf '%s: conversion failed (%s)\n' "$name" "$build/convert.log"
            exit 1
        fi
        if ! binary=$(bash "$here/cargo-artifact.sh" "$build/rust" 2>> "$build/convert.log"); then
            printf '%s: invalid Cargo executable receipt (%s)\n' "$name" "$build/convert.log"
            exit 1
        fi
        ln -s "$binary" "$work/bin/$name"
    else
        for input in "$fixture/"*; do
            if [[ -f $input ]]; then cp "$input" "$build/"; fi
        done
        cp -R "$std" "$build/std"
        printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > "$build/workspace.blood"
        git -C "$build" init -q
        if ! (cd "$build" && "$here/convert.sh" "$bir" "$build/db" '' "$build/rust") > "$build/convert.log" 2>&1; then
            printf '%s: conversion failed (%s)\n' "$name" "$build/convert.log"
            exit 1
        fi
        ln -s "$build/rust/program" "$work/bin/$name"
    fi
    # reuse the checked-in oracle; never regenerate its expected streams here
    if B2R_CORPUS_IN_SLOT=$replay_in_slot B2R_CORPUS_WORK="$work" B2R_CORPUS_BINARIES="$work/bin" \
        "$corpus/replay.sh" check "$name" > "$build/replay.log" 2>&1; then
        tail -n 3 "$build/replay.log"
    else
        printf '%s: oracle mismatch or execution failure (%s)\n' "$name" "$build/replay.log"
        exit 1
    fi
)

converted=0
passed=0
failed=0
names=("$@")
for ((first=0; first<$#; first+=jobs)); do
    pids=()
    for ((i=first; i<first+jobs && i<$#; i++)); do
        name=${names[i]}
        run_case "$name" > "$work/$name.log" 2>&1 &
        pids+=("$!")
    done
    for j in "${!pids[@]}"; do
        name=${names[first+j]}
        if wait "${pids[j]}"; then passed=$((passed + 1)); else failed=$((failed + 1)); fi
        tail -n +1 "$work/$name.log"
        if [[ -x $work/bin/$name ]]; then converted=$((converted + 1)); fi
    done
done
printf 'BIR corpus: %s/%s converted, %s passed, %s failed\n' "$converted" "$#" "$passed" "$failed"
(( failed == 0 ))
