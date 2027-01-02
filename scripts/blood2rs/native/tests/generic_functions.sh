#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: generic_functions.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws=$scratch/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/generic_fn_probe.blood
cp "$here/generic_fn_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
roots=(generic_fn_probe.relay 'generic_fn_probe.concrete calls preserve pure generic values')
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --test "$scratch/generated.rs" -o "$scratch/generated-tests"
"$scratch/generated-tests"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generic_fn_probe "$scratch/generated.rs" -o "$scratch/libgeneric_fn_probe.rlib"
cat > "$scratch/consumer.rs" <<'EOF'
use generic_fn_probe::{Measure, relay};
struct BoxedNumber(u64);
impl Measure for BoxedNumber {
    fn units(value: &Self) -> u64 { value.0 }
}
fn main() {
    assert_eq!(relay(&BoxedNumber(7)), 7);
}
EOF
"$heavy" rustc --edition=2024 --extern "generic_fn_probe=$scratch/libgeneric_fn_probe.rlib" "$scratch/consumer.rs" -o "$scratch/consumer"
"$scratch/consumer"
refuse() {
    local label=$1 edit=$2 reason=$3
    jq -c "$edit" "$scratch/facts.json" > "$scratch/$label.json"
    if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/$label.json" "$scratch/$label.rs" "${roots[@]}" 2> "$scratch/$label.stderr"; then
        echo "accepted contradictory generic proof: $label" >&2; exit 1
    fi
    grep "$reason" "$scratch/$label.stderr"
    test ! -e "$scratch/$label.rs"
}
refuse missing_access '(.open_template_proofs[] | select(.caller=="generic_fn_probe.keep") | .facts_complete) = false' 'facts schema/source identity mismatch'
refuse wrong_type '(.expressions[] | select(.callee=="generic_fn_probe.keep" and .phase=="checked") | .type_args[0]) = "bool"' 'generic call needs a paired checked type instantiation'
refuse wrong_bound '(.open_template_proofs[] | select(.caller=="generic_fn_probe.units") | .expressions[] | select(.callee_kind=="trait_op") | .evidence[0].parameter) += 1' 'trait call needs identical typed and checked implementation evidence'
span=$(jq -r '[.expressions[] | select(.callee=="generic_fn_probe.keep" and .phase=="checked")][0] | "\(.start)..\(.end)"' "$scratch/facts.json")
refuse null_type '(.expressions[] | select(.callee=="generic_fn_probe.keep" and .phase=="checked") | .type_args[0]) = null' "$rel:$span: missing or invalid checked type argument at index 0"
