#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: generic_field_defaults.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
cp "$here/generic_field_default_probe.blood" "$ws/app/"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
git -C "$ws" init -q
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
rel=(app/generic_field_default_probe.blood std/option.blood std/num.blood)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "${rel[@]}" > "$work/raw.jsonl"
for r in "${rel[@]}"; do
    name=${r##*/}
    "$heavy" "$syntax" "$ws/$r" "$r" > "$work/$name.syntax.json"
    jq -es --arg r "$r" '[.[] | select(.kind=="facts" and .report.source_file==$r) | .report] | if length==1 then .[0] else error("expected one report") end' "$work/raw.jsonl" > "$work/$name.facts.json"
done
rows=$(cd "$ws"; find . \( -name .git -o -name .blood -o -name __pycache__ \) -prune -o \
    -type f \( -name '*.blood' -o -name package.lock \) -print0 | xargs -0 shasum -a 256 | \
    jq -RsSc 'split("\n") | map(select(length>0) | capture("^(?<value>[0-9a-f]{64})  \\./(?<key>.*)$")) | from_entries')
file_row() {
    local r=$1 f=$2 s=$work/${1##*/}.syntax.json
    jq -nc --arg rel "$r" --arg source "$ws/$r" --arg f "$f" --arg fh "$(sha "$f")" --arg s "$s" --arg sh "$(sha "$s")" \
        '{relative:$rel,source:$source,facts:$f,facts_sha256:$fh,syntax:$s,syntax_sha256:$sh}'
}
manifest() {
    jq -n --arg ws "$ws" --arg wd "$(printf %s "$rows" | shasum -a 256 | cut -d ' ' -f 1)" --arg fd "$(sha "$facts")" --arg sd "$(sha "$syntax")" \
        --argjson probe "$(file_row "${rel[0]}" "$1")" --argjson option "$(file_row "${rel[1]}" "${3:-$work/option.blood.facts.json}")" \
        --argjson num "$(file_row "${rel[2]}" "$work/num.blood.facts.json")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$fd,semantic_exporter_sha256:$fd,syntax_exporter_sha256:$sd,files:[$probe,$option,$num]}' > "$2"
}
probe=$work/generic_field_default_probe.blood.facts.json
roots=(generic_field_default_probe.make generic_field_default_probe.Choice)
manifest "$probe" "$work/manifest.json"
(cd "$ws" && "$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}")
mkdir -p "$work/check/src"
printf '[package]\nname="generic-field-default-check"\nversion="0.0.0"\nedition="2024"\n[lib]\npath="%s"\n[dependencies]\nheme-rt={path="%s/crates/heme-rt"}\n' "$work/generated.rs" "$repo" > "$work/check/Cargo.toml"
cat > "$work/check/src/main.rs" <<'EOF'
use generic_field_default_check::{Choice, make};
use heme_rt::Hash;
fn main() {
    let p = make().pocket;
    assert_eq!(p.seed, "hello");
    assert!(p.values.is_empty());
    assert_eq!(p.history, vec![None]);
    assert_eq!(Choice { value: None }.hash(), 446184548581385422);
    assert_eq!(Choice { value: Some(0) }.hash(), 11275673213405289299);
    assert_eq!(Choice { value: Some(17) }.hash(), 11257979872286956262);
}
EOF
"$heavy" cargo run --offline --manifest-path "$work/check/Cargo.toml"
refuse() {
    local label=$1 edit=$2
    jq -c "$edit" "$probe" > "$work/$label.json"
    manifest "$work/$label.json" "$work/$label.manifest.json"
    if (cd "$ws" && "$converter" --manifest "$work/$label.manifest.json" "$work/$label.rs" "${roots[@]}") 2> "$work/$label.stderr"; then
        echo "accepted contradictory generic aggregate facts: $label" >&2
        exit 1
    fi
    grep 'field default requires' "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse wrong_instantiation '(.contracts[] | select(.caller=="generic_field_default_probe.Settings") | .values[] | select(.kind=="make_struct") | .ty.spell) = "generic_field_default_probe.Pocket<u64>"'
refuse wrong_copied_tag '(.contracts[] | select(.caller=="generic_field_default_probe.Settings") | .values[] | select(.kind=="make_enum") | .number) = 1'
jq -c '.contracts |= map(select(.caller!="std.Hash_for_Option"))' "$work/option.blood.facts.json" > "$work/missing-option-hash.json"
manifest "$probe" "$work/missing-option-hash.manifest.json" "$work/missing-option-hash.json"
if (cd "$ws" && "$converter" --manifest "$work/missing-option-hash.manifest.json" "$work/missing-option-hash.rs" "${roots[@]}") 2> "$work/missing-option-hash.stderr"; then
    echo 'accepted an Option hash without a checked implementation' >&2
    exit 1
fi
grep 'Option field lacks exact standard and payload Hash evidence' "$work/missing-option-hash.stderr"
test ! -e "$work/missing-option-hash.rs"
