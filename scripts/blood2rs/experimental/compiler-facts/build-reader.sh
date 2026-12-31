#!/usr/bin/env bash
# Build an isolated reader instead of modifying the original compiler checkout.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
upstream=$(cd "$1" && pwd)
out=$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$2")
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
[ "$(git -C "$upstream" rev-parse HEAD)" = "$pin" ] || {
    echo "expected Blood source revision $pin" >&2
    exit 1
}
work=$(mktemp -d "${TMPDIR:-/tmp}/blood2rs-build.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/src"
git -C "$upstream" archive "$pin" std compiler package.blood pkg/{diff,binfmt,core,verify} |
    tar -x -C "$work/src"
cd "$work/src"
git init -q
printf '%s\n' 'Workspace { members: ["std", "compiler", "pkg/**"] }' > workspace.blood
git apply "$here/compiler.patch"
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=256 BLOOD_CACHE_DIR="$work/cache"
blood load --stage-only .
blood build --dev blood.drive.facts_main -o "$out"

