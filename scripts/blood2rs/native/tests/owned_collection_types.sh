#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: owned_collection_types.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws=$scratch/workspace
mkdir -p "$ws/app" "$scratch/src"
git -C "$ws" init -q
cp -R "$pinned/std" "$ws/std"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/owned_collection_types_probe.blood
cp "$here/owned_collection_types_probe.blood" "$ws/$rel"
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/src/lib.rs" collection_probe.Table
cat > "$scratch/Cargo.toml" <<EOF
[package]
name = "collection-types-probe"
version = "0.1.0"
edition = "2024"
[dependencies]
heme-rt = { path = "$repo/crates/heme-rt" }
EOF
"$heavy" cargo build --offline --manifest-path "$scratch/Cargo.toml"
jq -c '(.contracts[] | select(.caller=="collection_probe.Table") | .fields[] | select(.name=="lanes") | .ty.spell) = "std.Vec<[[i16; 2]; 3]>"' "$scratch/facts.json" > "$scratch/wrong-type.json"
if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/wrong-type.json" "$scratch/refused.rs" collection_probe.Table 2> "$scratch/refused.stderr"; then
    echo 'accepted contradictory collection kind' >&2
    exit 1
fi
grep 'owned collection fields need exact checked nominal types' "$scratch/refused.stderr"
test ! -e "$scratch/refused.rs"
