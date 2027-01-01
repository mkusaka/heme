#!/usr/bin/env bash
# Each compiler/reader invocation uses a separate shared slot.
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: enum_derives.sh COMPILER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
workspace=$scratch/workspace
mkdir -p "$workspace/app"
cp -R "$pinned/std" "$workspace/std"
git -C "$workspace" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$workspace/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$workspace/app/package.blood"
rel=app/enum_derives_probe.blood
cp "$here/enum_derives_probe.blood" "$workspace/$rel"
(cd "$workspace" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$workspace" "$scratch/facts-db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$workspace/$rel" "$rel" > "$scratch/syntax.json"
mkdir "$scratch/src"
root=examples.Event
"$converter" "$workspace/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/src/lib.rs" "$root"
cat > "$scratch/Cargo.toml" <<EOF
[package]
name = "enum-derives-probe"
version = "0.1.0"
edition = "2024"

[dependencies]
heme-rt = { path = "$repo/crates/heme-rt" }
EOF
mkdir "$scratch/tests"
cat > "$scratch/tests/behavior.rs" <<'EOF'
use enum_derives_probe::examples__Event as Event;
use heme_rt::Hash;

#[test]
fn blood_show_and_hash() {
    let empty = Event::Empty;
    assert_eq!(empty.to_string(), "Event.Empty");
    assert_eq!(empty.hash(), 12638153115695167455);
    let tuple = Event::Tuple(-2, ());
    assert_eq!(tuple.to_string(), "Event.Tuple { 0: -2, 1: () }");
    assert_eq!(tuple.hash(), 17857014381982216150);
    let named = Event::Record { label: "Rust".into(), count: 4 };
    assert_eq!(named.to_string(), "Event.Record { label: Rust, count: 4 }");
}
EOF
"$heavy" cargo test --offline --manifest-path "$scratch/Cargo.toml"
# Source view and the compiler's variant order must agree before an ordinal hash can emit.
jq -c '(.contracts[] | select(.caller=="examples.Event") | .variants) |= reverse' "$scratch/facts.json" > "$scratch/reordered.json"
if "$converter" "$workspace/$rel" "$scratch/syntax.json" "$scratch/reordered.json" "$scratch/reordered.rs" "$root" 2> "$scratch/reordered.stderr"; then
    echo 'accepted contradictory variant order' >&2
    exit 1
fi
grep 'enum derive needs exact nominal fields and variant order' "$scratch/reordered.stderr"
test ! -e "$scratch/reordered.rs"
