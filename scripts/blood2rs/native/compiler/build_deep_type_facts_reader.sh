#!/usr/bin/env bash
# Build from the prepared r3b exporter in a fresh, private copy.
# On a shared host run this script through the long build slot.
set -euo pipefail
[[ $# == 3 ]] || { echo 'usage: build_deep_type_facts_reader.sh BLOOD PREPARED_R3B_SRC NEW_OUT' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'use the absolute Blood executable path' >&2; exit 2;; esac
blood=$1
source=$(cd "$2" && pwd -P)
parent=$(cd "$(dirname "$3")" && pwd -P)
out="$parent/$(basename "$3")"
case "$out" in "$source"|"$source"/*) echo 'output must be outside the prepared source' >&2; exit 2;; esac
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$out"
cp -R "$source" "$out/src"
cd "$out/src"
git apply --check "$here/facts-deep-type-slots.patch"
git apply "$here/facts-deep-type-slots.patch"
export BLOOD_CACHE_DIR="$out/cache"
"$blood" --db "$out/db" build --offline --dev blood.drive.facts_main -o "$out/blood-facts"
