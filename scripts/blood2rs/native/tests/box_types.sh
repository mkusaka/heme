#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: box_types.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
cp "$here/box_types_probe.blood" "$ws/app/"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
git -C "$ws" init -q
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
rel=(app/box_types_probe.blood std/mem/box.blood)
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
        --argjson probe "$(file_row "${rel[0]}" "$1")" --argjson provider "$(file_row "${rel[1]}" "$2")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$fd,semantic_exporter_sha256:$fd,syntax_exporter_sha256:$sd,files:[$probe,$provider]}' > "$3"
}
probe=$work/box_types_probe.blood.facts.json
provider=$work/box.blood.facts.json
manifest "$probe" "$provider" "$work/manifest.json"
roots=(box_types_probe.empty_root box_types_probe.child box_types_probe.branch box_types_probe.populated)
(cd "$ws" && "$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}")
mkdir -p "$work/check/src"
printf '[package]\nname="box-types-check"\nversion="0.0.0"\nedition="2024"\n[lib]\npath="%s"\n[dependencies]\nheme-rt={path="%s/crates/heme-rt"}\n' "$work/generated.rs" "$repo" > "$work/check/Cargo.toml"
cat > "$work/check/src/main.rs" <<'EOF'
use box_types_check::{Node, branch, child, empty_root, populated};
fn main() {
    assert!(empty_root().node.is_none());
    assert!(populated());
    let value = child();
    assert!(!value.is_empty());
    assert!(matches!(value.as_slice(), [Node::Leaf]));
    let Node::Branch { child } = branch() else { panic!("expected a branch") };
    assert!(matches!(child.as_slice(), [Node::Leaf]));
}
EOF
"$heavy" cargo run --offline --manifest-path "$work/check/Cargo.toml"
jq -c '(.contracts[] | select(.caller=="std.Box") | .fields[0].ty.spell) = "std.Vec<T>"' "$provider" > "$work/wrong-slot.json"
manifest "$probe" "$work/wrong-slot.json" "$work/wrong-slot.manifest.json"
if (cd "$ws" && "$converter" --manifest "$work/wrong-slot.manifest.json" "$work/wrong-slot.rs" "${roots[@]}") 2> "$work/wrong-slot.stderr"; then
    echo 'accepted contradictory box storage' >&2
    exit 1
fi
grep 'box type requires checked standard storage' "$work/wrong-slot.stderr"
test ! -e "$work/wrong-slot.rs"
jq -c '(.expressions[] | select(.callee=="std.Box.new" and .phase=="checked") | .args[0].lent) = false' "$probe" > "$work/wrong-transfer.json"
manifest "$work/wrong-transfer.json" "$provider" "$work/wrong-transfer.manifest.json"
if (cd "$ws" && "$converter" --manifest "$work/wrong-transfer.manifest.json" "$work/wrong-transfer.rs" "${roots[@]}") 2> "$work/wrong-transfer.stderr"; then
    echo 'accepted a box construction without its checked source transfer' >&2
    exit 1
fi
grep 'invalid checked call evidence for std.Box.new' "$work/wrong-transfer.stderr"
test ! -e "$work/wrong-transfer.rs"
