#!/usr/bin/env bash
# Restore the checked-in observations in a fresh directory. The native
# importer will authenticate this workspace before using the reports.
set -euo pipefail
if [[ $# != 3 ]]; then
    echo 'usage: stage_corpus.sh CORPUS PINNED_STD_TAR FRESH_DATA' >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd -P)
corpus=$1
std_tar=$2
out=$3
mkdir -- "$out"
xz -dc "$here/data/corpus-reports.tar.xz" | tar -xf - -C "$out"
workspace=$out/workspace
tar -xf "$std_tar" -C "$workspace"
mkdir "$workspace/programs"
for program in "$corpus"/[0-9][0-9]-*; do
    package="$workspace/programs/${program##*/}"
    mkdir "$package"
    cp "$program/"*.blood "$package/"
    for host_source in "$program/"*.c; do
        if [[ -f $host_source ]]; then cp "$host_source" "$package/"; fi
    done
done
