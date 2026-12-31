#!/usr/bin/env bash
# Run Blood's official deriver on the unchanged dependency closure.
# Usage: BLOOD_DIR=... ./prepare-derive.sh <heme checkout> <new disposable directory>
set -eu
heme=$(cd "$1" && pwd)
src="$BLOOD_DIR/pinned"
if [ ! -d "$src" ]; then src="$BLOOD_DIR/src"; fi
mkdir -m 700 "$2"
tmp=$(cd "$2" && pwd)
mkdir -p "$tmp/pinned/apps" "$tmp/pinned/pkg"
git init -q "$tmp/pinned"
ln -s "$BLOOD_DIR/toolchain" "$tmp/toolchain"
cp -a "$src/std" "$tmp/pinned/"
cp -a "$src/apps/bbench" "$tmp/pinned/apps/"
cp -a "$src/pkg/binfmt" "$src/pkg/rational" "$tmp/pinned/pkg/"
printf '%s\n' 'Workspace { members: ["std", "pkg/**", "apps/*"] }' > "$tmp/pinned/workspace.blood"
BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=128 BLOOD_DIR="$tmp" B2R_WORK="$tmp/work" python3 "$heme/scripts/blood2rs/derive.py" "$tmp/expanded" apps/bbench --tests
