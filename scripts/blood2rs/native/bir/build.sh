#!/usr/bin/env bash
# Build the Rust-emitting compiler fork in a new, private directory.
set -euo pipefail
if (( $# != 3 )); then echo 'usage: build.sh OFFICIAL_BLOOD PINNED_BLOOD_CHECKOUT NEW_OUT' >&2; exit 2; fi
blood=$(realpath "$1")
source_dir=$(realpath "$2")
parent=$(realpath "$(dirname "$3")")
out="$parent/$(basename "$3")"
here=$(cd "$(dirname "$0")" && pwd)
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
[[ $(git -C "$source_dir" rev-parse HEAD) == "$pin" ]]
case "$out" in "$source_dir"|"$source_dir"/*) echo 'output must be outside the pinned checkout' >&2; exit 2;; esac
mkdir "$out"
mkdir "$out/src"
git -C "$source_dir" archive "$pin" | tar -xf - -C "$out/src"
git -C "$out/src" init -q
git -C "$out/src" apply "$here/driver.patch" "$here/test_driver.patch"
cp "$here"/lower_*.blood "$out/src/compiler/drive/qv2/"
export BLOOD_CACHE_DIR="$out/cache" TMPDIR="$out/tmp"
mkdir "$TMPDIR"
cd "$out/src"
exec "$blood" build --offline --dev --db "$out/db" blood.drive.main -o "$out/blood-bir"
