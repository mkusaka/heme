#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: default_derive.sh CONVERTER FACTS DERIVE_PATHS_SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws=$scratch/workspace
mkdir -p "$ws/app" "$scratch/src" "$scratch/tests"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/default_derive_probe.blood
cp "$here/default_derive_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" std/num.blood > "$scratch/raw.jsonl"
for path in "$rel" std/num.blood; do
    prefix="$scratch/${path##*/}"
    jq -ce --arg rel "$path" 'select(.kind=="facts" and .report.source_file==$rel).report' "$scratch/raw.jsonl" > "$prefix.facts.json"
    "$heavy" "$syntax" "$ws/$path" "$path" > "$prefix.syntax.json"
done
sha() { shasum -a 256 "$1" | awk '{print $1}'; }
workspace_sha=$(cd "$ws" && ruby -rjson -rdigest -e '
    files=Dir.glob("**/{*.blood,package.lock}").sort.to_h { |p| [p,Digest::SHA256.file(p).hexdigest] }
    puts Digest::SHA256.hexdigest(JSON.generate(files))')
file_row() {
    jq -n --arg src "$ws/$1" --arg rel "$1" --arg f "$2" --arg s "$3" --arg fh "$(sha "$2")" --arg sh "$(sha "$3")" \
        '{relative:$rel,source:$src,facts:$f,facts_sha256:$fh,syntax:$s,syntax_sha256:$sh}'
}
manifest() {
    jq -n --arg ws "$ws" --arg wd "$workspace_sha" --arg syn "$(sha "$syntax")" --arg sem "$(sha "$facts")" \
        --argjson own "$(file_row "$rel" "$1" "$2")" \
        --argjson std "$(file_row std/num.blood "$scratch/num.blood.facts.json" "$scratch/num.blood.syntax.json")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$sem,semantic_exporter_sha256:$sem,syntax_exporter_sha256:$syn,files:[$own,$std]}' > "$3"
}
program="$scratch/${rel##*/}"
manifest "$program.facts.json" "$program.syntax.json" "$scratch/manifest.json"
roots=(default_probe.Outer default_probe.Pick)
(cd "$ws" && "$converter" --manifest "$scratch/manifest.json" "$scratch/src/lib.rs" "${roots[@]}")
cat > "$scratch/Cargo.toml" <<EOF
[package]
name = "default-derive-probe"
version = "0.1.0"
edition = "2024"
[dependencies]
heme-rt = { path = "$repo/crates/heme-rt" }
EOF
cat > "$scratch/tests/behavior.rs" <<'EOF'
use default_derive_probe::{Outer, Pick};
#[test]
fn checked_defaults() {
    let a = Outer::<u64>::default();
    assert_eq!(a.inner.label, "label");
    assert_eq!(a.inner.rank, 0);
    assert_eq!(a.zeros, [0; 40]);
    assert!(a.items.is_empty());
    assert_eq!(a.item, 0);
    assert!(matches!(Pick::default(), Pick::Chosen { value: 8, label } if label.is_empty()));
}
EOF
"$heavy" cargo test --offline --manifest-path "$scratch/Cargo.toml"
refuse() {
    local label=$1 facts_file=$2 syntax_file=$3 reason=$4
    manifest "$facts_file" "$syntax_file" "$scratch/$label.manifest.json"
    if (cd "$ws" && "$converter" --manifest "$scratch/$label.manifest.json" "$scratch/$label.rs" "${roots[@]}") 2> "$scratch/$label.stderr"; then
        echo "accepted contradictory derive metadata: $label" >&2; exit 1
    fi
    grep "$reason" "$scratch/$label.stderr"
    test ! -e "$scratch/$label.rs"
}
jq -c '(.declarations[] | select(.canonical=="default_probe.Pick") | .variants[] | select(.name=="Other") | .default_mark) = true' "$program.syntax.json" > "$scratch/wrong-choice.json"
refuse wrong_choice "$program.facts.json" "$scratch/wrong-choice.json" 'syntax/source identity mismatch'
jq -c 'del(.contracts[] | select(.caller=="default_probe.Default_for_Pick"))' "$program.facts.json" > "$scratch/missing-derive.json"
refuse missing_derive "$scratch/missing-derive.json" "$program.syntax.json" 'Default derive needs exact checked nominal and derive identities'
