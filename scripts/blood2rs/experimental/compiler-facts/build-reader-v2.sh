#!/usr/bin/env bash
# Offline isolated native build of the experimental pinned compiler reader.
set -euo pipefail
if [ "$#" -ne 3 ]; then
  echo "usage: $0 BLOOD_CHECKOUT NEW_WORK_DIRECTORY COMPILER_PATCH" >&2
  exit 2
fi
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
upstream=$(cd "$1" && pwd)
out=$(python3 -c 'import pathlib,sys; print(pathlib.Path(sys.argv[1]).resolve())' "$2")
patch=$(realpath "$3")
[ "$(git -C "$upstream" rev-parse HEAD)" = "$pin" ] || {
  echo "expected pinned Blood source $pin" >&2; exit 1
}
[ ! -e "$out" ] || { echo "require a new work directory" >&2; exit 1; }
case "$out" in "$upstream"|"$upstream"/*) echo "work directory must be outside source checkout" >&2; exit 1;; esac
actual_version=$(blood --version)
printf "%s\n" "$actual_version"
case "$actual_version" in "blood 0.0.28 "*) ;; *) echo "expected official Blood 0.0.28" >&2; exit 1;; esac
mkdir -p "$out/src" "$out/tmp"
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=256 BLOOD_STD_STORE=0
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_CACHE_DIR="$out/cache" TMPDIR="$out/tmp"
git -C "$upstream" archive "$pin" std compiler package.blood pkg/{diff,binfmt,core,verify} | tar -x -C "$out/src"
cd "$out/src"
git init -q
printf '%s\n' 'Workspace { members: ["std", "compiler", "pkg/**"] }' > workspace.blood
git apply --check "$patch"
git apply "$patch"
blood load --stage-only .
blood build --dev blood.drive.facts_main -o "$out/blood-facts-v2"
sha256sum "$patch" "$out/blood-facts-v2"
