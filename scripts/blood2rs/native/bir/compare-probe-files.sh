#!/usr/bin/env bash
# Compare two probe working directories without following symbolic links.
set -euo pipefail
if (( $# != 2 )); then
    echo 'usage: compare-probe-files.sh NATIVE_FILES RUST_FILES' >&2
    exit 2
fi
if [[ ! -d $1 || -L $1 || ! -d $2 || -L $2 ]]; then
    echo 'probe outputs must be ordinary directories' >&2
    exit 2
fi
from=$(realpath "$1")
to=$(realpath "$2")
scratch=$(mktemp -d "${TMPDIR:-/tmp}/bir-file-compare.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

mismatch() {
    printf 'probe file mismatch (%s): %q\n' "$1" "$2" >&2
    return 1
}

compare_side() {
    local left=$1 right=$2 path rel peer
    find "$left" -mindepth 1 -print0 > "$scratch/entries" || return 1
    while IFS= read -r -d '' path; do
        rel=${path#"$left/"}
        peer=$right/$rel
        if [[ -L $path ]]; then
            [[ -L $peer ]] || { mismatch 'expected a symbolic link' "$rel"; return 1; }
            readlink -n "$path" > "$scratch/left" || return 1
            readlink -n "$peer" > "$scratch/right" || return 1
            cmp -s "$scratch/left" "$scratch/right" || { mismatch 'different link target' "$rel"; return 1; }
        elif [[ -d $path ]]; then
            [[ ! -L $peer && -d $peer ]] || { mismatch 'expected a directory' "$rel"; return 1; }
        elif [[ -f $path ]]; then
            [[ ! -L $peer && -f $peer ]] || { mismatch 'expected a regular file' "$rel"; return 1; }
            cmp -s "$path" "$peer" || { mismatch 'different file bytes' "$rel"; return 1; }
        else
            mismatch 'unsupported special file' "$rel"
            return 1
        fi
    done < "$scratch/entries"
}

compare_side "$from" "$to" || exit 1
compare_side "$to" "$from" || exit 1
