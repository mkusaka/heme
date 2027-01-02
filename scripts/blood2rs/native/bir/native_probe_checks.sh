#!/usr/bin/env bash
# Fatal assertions for native differential runners. Bash 3.2 can continue past a
# failing standalone [[ ... ]] even with errexit enabled.

bir_native_status() {
    local label=$1 expected=$2 native=$3 converted=${4-}
    if (( $# == 4 )); then
        if [[ $native == "$expected" && $converted == "$expected" ]]; then return 0; fi
        printf '%s: expected exit %s; native exited %s, Rust exited %s\n' "$label" "$expected" "$native" "$converted" >&2
    else
        if [[ $native == "$expected" ]]; then return 0; fi
        printf '%s: expected exit %s; native exited %s\n' "$label" "$expected" "$native" >&2
    fi
    exit 1
}

bir_native_unpublished() {
    local dir=$1 published
    if [[ ! -d $dir || -L $dir ]]; then
        printf 'expected a real scratch directory after refusal: %s\n' "$dir" >&2
        exit 1
    fi
    if ! published=$(find "$dir" -mindepth 1 -print -quit); then
        printf 'could not inspect native refusal output: %s\n' "$dir" >&2
        exit 1
    fi
    if [[ -n $published ]]; then
        printf 'native refusal unexpectedly published: %s\n' "$published" >&2
        exit 1
    fi
}
