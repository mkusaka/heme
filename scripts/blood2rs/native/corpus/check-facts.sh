#!/usr/bin/env bash
# Replay the real checked corpus reports; run via heavy with prebuilt tools.
set -euo pipefail
umask 077
if [[ $# != 6 ]]; then
    echo 'usage: check-facts.sh CONVERTER REGRESSION_RUNNER PINNED_BLOOD_SOURCE RUSTC RUNTIME_DIR FRESH_OUT' >&2
    exit 2
fi
for path in "$@"; do
    [[ $path = /* ]] || { echo 'use absolute paths' >&2; exit 2; }
done
corpus=$(cd "$(dirname "$0")" && pwd -P)
out=$6
mkdir -- "$out"
blood_rev=c3b7430d145ebedb7248e0b92a86780d14c8c211
git --no-replace-objects -C "$3" archive "$blood_rev" std > "$out/std.tar"
bash "$corpus/../tests/regression/stage_corpus.sh" "$corpus" "$out/std.tar" "$out/corpus-data"
rm "$out/std.tar"
exec "$2" --corpus "$1" "$4" "$5" "$out/corpus-data" "$corpus" "$out/results"
