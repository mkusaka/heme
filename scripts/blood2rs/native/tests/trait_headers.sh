#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 || $# == 6 ]] || { echo 'usage: trait_headers.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH [METHOD_FACTS]' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5 method_facts=${6:-}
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
rel=app/trait_impl_probe.blood
cp "$here/trait_impl_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
roots=(trait_probe.Project trait_probe.Holder trait_probe.Sample)
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-name trait_probe --crate-type=lib "$scratch/generated.rs" -o "$scratch/libtrait_probe.rlib"
# This is a Rust consumer of the generated interfaces, not generated impl code.
cat > "$scratch/interface.rs" <<'EOF'
use trait_probe::{Holder, Measure, Project, Sample};

struct Probe(Sample);
impl Measure for Probe {
    fn score(value: &Self, extra: u64) -> u64 { value.0.base + extra }
    fn reset(value: &mut Self) { value.0.base = 0 }
}
impl Project<u64> for Probe {
    fn project(value: &Self, input: &u64) -> u64 { value.0.base + input }
}
fn main() {
    let mut x = Holder { value: Probe(Sample { base: 8 }) };
    assert_eq!(Probe::score(&x.value, 5), 13);
    Probe::reset(&mut x.value);
    assert_eq!(Probe::project(&x.value, &3), 3);
}
EOF
"$heavy" rustc --edition=2024 --extern "trait_probe=$scratch/libtrait_probe.rlib" "$scratch/interface.rs" -o "$scratch/verify"
"$scratch/verify"
jq -c '(.contracts[] | select(.caller=="trait_probe.Measure") | .ops[0].params[0].mode) = "move"' "$scratch/facts.json" > "$scratch/wrong-mode.json"
if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/wrong-mode.json" "$scratch/refused.rs" "${roots[@]}" 2> "$scratch/refused.stderr"; then exit 1; fi
grep 'trait member lacks a matching supported checked signature' "$scratch/refused.stderr"
test ! -e "$scratch/refused.rs"
impl_id=$(jq -er '.declarations[] | select(.kind=="impl") | .id' "$scratch/syntax.json")
if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/unchecked-impl.rs" "$rel::@impl:$impl_id" 2> "$scratch/impl.stderr"; then exit 1; fi
grep 'unsupported trait implementation' "$scratch/impl.stderr"
test ! -e "$scratch/unchecked-impl.rs"

[[ -n $method_facts ]] || exit 0
"$heavy" "$method_facts" "$ws" "$scratch/method-db" --batch "$rel" > "$scratch/method-raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/method-raw.jsonl" > "$scratch/method-facts.json"
impl_root="$rel::@impl:$impl_id"
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/method-facts.json" "$scratch/implementation.rs" "$impl_root"
"$heavy" rustc --edition=2024 --crate-name trait_probe --crate-type=lib "$scratch/implementation.rs" -o "$scratch/libtrait_methods.rlib"
cat > "$scratch/methods.rs" <<'EOF'
use trait_probe::{Measure, Sample};
fn main() {
    let mut input = Sample { base: 8 };
    assert_eq!(Sample::score(&input, 5), 13);
    Sample::reset(&mut input);
    assert_eq!(Sample::score(&input, 3), 3);
}
EOF
"$heavy" rustc --edition=2024 --extern "trait_probe=$scratch/libtrait_methods.rlib" "$scratch/methods.rs" -o "$scratch/verify-methods"
"$scratch/verify-methods"

test_root='trait_probe.explicit trait methods use their resolved implementation'
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/method-facts.json" "$scratch/trait-test.rs" "$test_root"
"$heavy" rustc --edition=2024 --test "$scratch/trait-test.rs" -o "$scratch/trait-test"
"$scratch/trait-test"
refuse_dispatch() {
    local label=$1 edit=$2 reason=$3
    jq -c "$edit" "$scratch/method-facts.json" > "$scratch/$label.json"
    if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/$label.json" "$scratch/$label.rs" "$test_root" 2> "$scratch/$label.stderr"; then
        echo "accepted corrupt trait dispatch: $label" >&2; exit 1
    fi
    grep "$reason" "$scratch/$label.stderr"
    test ! -e "$scratch/$label.rs"
}
refuse_dispatch wrong_witness_id '(.expressions[] | select(.callee_kind=="trait_op" and .phase=="checked") | .evidence[0].id) += 1' 'trait call needs identical typed and checked implementation evidence'
refuse_dispatch wrong_witness_slot '(.expressions[] | select(.callee_kind=="trait_op") | .evidence[0].slot_path[0]) = 999999' 'trait implementation witness disagrees with checked evidence graph'
refuse_dispatch wrong_witness_target '(.evidence_graphs[] | .rows[] | select(.kind=="impl") | .path.hops[0].id_lo) += 1' 'trait dispatch evidence contradicts its implementation or trait Contract'

refuse_method() {
    local label=$1 edit=$2
    jq -c "$edit" "$scratch/method-facts.json" > "$scratch/$label.json"
    if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/$label.json" "$scratch/$label.rs" "$impl_root" 2> "$scratch/$label.stderr"; then
        echo "accepted corrupt method Access: $label" >&2; exit 1
    fi
    grep 'facts schema/source identity mismatch' "$scratch/$label.stderr"
    test ! -e "$scratch/$label.rs"
}
refuse_method wrong_owner_id '.method_access[0].id_lo += 1'
refuse_method duplicate_access '.method_access += [.method_access[0]]'
refuse_method incomplete_access '.method_access[0].facts_complete = false'
refuse_method missing_checked_body 'del(.declarations[] | select((.caller|endswith("#method:0")) and .phase=="checked"))'
refuse_method wrong_method_type '(.declarations[] | select((.caller|endswith("#method:0")) and .phase=="checked") | .params[1].ty) = "u32"'
