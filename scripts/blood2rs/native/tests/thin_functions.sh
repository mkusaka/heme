#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: thin_functions.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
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
rel=app/thin_function_probe.blood
cp "$here/thin_function_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$work/raw.jsonl" > "$work/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$work/syntax.json"
roots=(thin_function_probe.Table thin_function_probe.apply thin_function_probe.forward)
"$converter" "$ws/$rel" "$work/syntax.json" "$work/facts.json" "$work/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generated "$work/generated.rs" -o "$work/libgenerated.rlib"
cat > "$work/check.rs" <<'EOF'
fn next(x: u64) -> u64 { x + 1 }
fn main() {
    assert_eq!(generated::apply(next, 2), 3);
    let table = generated::forward(next);
    assert_eq!((table.call)(6), 7);
}
EOF
"$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/check.rs" -o "$work/check"
"$work/check"
refuse() {
    local label=$1 edit=$2 reason=$3
    jq -c "$edit" "$work/facts.json" > "$work/$label.json"
    if "$converter" "$ws/$rel" "$work/syntax.json" "$work/$label.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory thin function facts: $label" >&2
        exit 1
    fi
    grep "$reason" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse wrong_signature '(.contracts[] | select(.caller=="thin_function_probe.Table") | .fields[0].ty.spell) = "fn(move u64) -> u64"' 'stored function fields require exact nominal Contracts'
refuse wrong_target '(.expressions[] | select(.caller=="thin_function_probe.apply" and .kind=="call" and .phase=="checked") | .target_local) = 1' 'thin function pointer call lacks an exact checked parameter'
refuse wrong_transfer '(.expressions[] | select(.caller=="thin_function_probe.forward" and .kind=="make_struct" and .phase=="checked") | .args[0].temp) = 1' 'function pointer field lacks a checked parameter-to-record transfer'
if "$converter" "$ws/$rel" "$work/syntax.json" "$work/facts.json" "$work/item.rs" thin_function_probe.item 2> "$work/item.stderr"; then
    echo 'accepted a pointer transfer from an unverified function item' >&2
    exit 1
fi
grep 'function pointer field lacks a checked parameter-to-record transfer' "$work/item.stderr"
test ! -e "$work/item.rs"
