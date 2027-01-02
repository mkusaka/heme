#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: literal_derives.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/literal_derive_probe.blood
cp "$here/literal_derive_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$work/raw.jsonl" > "$work/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$work/surface.json"
roots=(literal_derive_probe.Record literal_derive_probe.Entry)
"$converter" "$ws/$rel" "$work/surface.json" "$work/facts.json" "$work/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generated "$work/generated.rs" -o "$work/libgenerated.rlib"
cat > "$work/check.rs" <<'EOF'
use generated::{Entry, Label, Record};
fn main() {
    assert_eq!(<Record as Label>::label(&None), "quoted \"Record\"\nsecond line");
    assert_eq!(<Entry as Label>::label(&None), "quoted \"Entry\"\nsecond line");
}
EOF
"$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/check.rs" -o "$work/check"
"$work/check"
refuse() {
    local label=$1 edit=$2
    jq -c "$edit" "$work/facts.json" > "$work/$label.json"
    if "$converter" "$ws/$rel" "$work/surface.json" "$work/$label.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory derive facts: $label" >&2
        exit 1
    fi
    grep -E "literal_derive_probe.Record:$rel:[0-9]+-[0-9]+: derive literal_derive_probe.Label needs matching typed and checked literal method and trait Contracts" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse missing_typed 'del(.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record" and .phase=="typed"))'
refuse incomplete '(.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record" and .phase=="checked") | .facts_complete) = false'
refuse duplicate_checked '.literal_derive_methods += [.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record" and .phase=="checked")]'
refuse wrong_literal '(.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record" and .phase=="checked") | .text) += "x"'
refuse wrong_member '(.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record") | .member) += 1'
refuse wrong_target '(.literal_derive_methods[] | select(.caller=="literal_derive_probe.Label_for_Record") | .target_lo) += 1'
