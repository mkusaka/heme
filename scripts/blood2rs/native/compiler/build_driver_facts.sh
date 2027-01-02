#!/bin/bash
# Build the driver projections from a private copy of the r3b source.
# On the shared Mac, invoke this script through the heavy wrapper.
set -euo pipefail
if [ "$#" != 3 ]; then
    echo 'usage: build_driver_facts.sh BLOOD R3B-SOURCE FRESH-DIRECTORY' >&2
    exit 2
fi
blood=$1
src=$(cd "$2" && pwd -P)
out=$3
case $("$blood" --version) in
    'blood 0.0.28'|'blood 0.0.28 '*) ;;
    *) echo 'Blood 0.0.28 is required' >&2; exit 2 ;;
esac
blood=$(command -v "$blood")
blood=$(cd "$(dirname "$blood")" && pwd -P)/$(basename "$blood")
here=$(cd "$(dirname "$0")" && pwd -P)
out=$(cd "$(dirname "$out")" && pwd -P)/$(basename "$out")
case "$out/" in "$src/"*) echo 'output must be outside the reader source' >&2; exit 2;; esac
mkdir "$out"
mkdir "$out/src" "$out/tmp"
for name in compiler pkg std package.blood workspace.blood; do
    cp -R "$src/$name" "$out/src/"
done
git -C "$out/src" init -q
git -C "$out/src" apply "$here/driver-facts-ids.patch" "$here/driver-facts-contracts.patch"
cd "$out/src"
export BLOOD_CACHE_DIR="$out/cache" TMPDIR="$out/tmp"
"$blood" build blood.drive.facts_main --offline --dev --db "$out/db" -o "$out/blood-facts"
