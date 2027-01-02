#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: generic_nominal_types.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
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
rel=app/generic_nominal_types_probe.blood
cp "$here/generic_nominal_types_probe.blood" "$ws/$rel"
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" std/num.blood > "$scratch/raw.jsonl"
jq -ce --arg rel "$rel" 'select(.kind=="facts" and .report.source_file==$rel).report' "$scratch/raw.jsonl" > "$scratch/facts.json"
jq -ce 'select(.kind=="facts" and .report.source_file=="std/num.blood").report' "$scratch/raw.jsonl" > "$scratch/std-facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
"$heavy" "$syntax" "$ws/std/num.blood" std/num.blood > "$scratch/std-syntax.json"
sha() { shasum -a 256 "$1" | awk '{print $1}'; }
workspace_sha=$(cd "$ws" && ruby -rjson -rdigest -e '
    files=Dir.glob("**/{*.blood,package.lock}").sort.to_h { |p| [p,Digest::SHA256.file(p).hexdigest] }
    puts Digest::SHA256.hexdigest(JSON.generate(files))')
file_row() {
    jq -n --arg src "$ws/$1" --arg rel "$1" --arg f "$2" --arg s "$3" \
        --arg fh "$(sha "$2")" --arg sh "$(sha "$3")" \
        '{relative:$rel,source:$src,facts:$f,facts_sha256:$fh,syntax:$s,syntax_sha256:$sh}'
}
manifest() {
    local program=$1 out=$2
    jq -n --arg ws "$ws" --arg wd "$workspace_sha" --arg syn "$(sha "$syntax")" --arg sem "$(sha "$facts")" \
        --argjson own "$(file_row "$rel" "$program" "$scratch/syntax.json")" \
        --argjson std "$(file_row std/num.blood "$scratch/std-facts.json" "$scratch/std-syntax.json")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$sem,semantic_exporter_sha256:$sem,syntax_exporter_sha256:$syn,files:[$own,$std]}' > "$out"
}
manifest "$scratch/facts.json" "$scratch/manifest.json"
(cd "$ws" && "$converter" --manifest "$scratch/manifest.json" "$scratch/src/lib.rs" generic_probe.Root)
cat > "$scratch/Cargo.toml" <<EOF
[package]
name = "generic-nominal-types-probe"
version = "0.1.0"
edition = "2024"
[dependencies]
heme-rt = { path = "$repo/crates/heme-rt" }
EOF
mkdir "$scratch/tests"
cat > "$scratch/tests/construct.rs" <<'EOF'
use generic_nominal_types_probe::{Item, Message, Root};
#[test]
fn instantiate_checked_nominals() {
    let root = Root {
        defaulted: Item { value: 42 },
        explicit: Item { value: "hello".into() },
        nested: Message::Value(Message::Value(17)),
    };
    assert_eq!(root.defaulted.to_string(), "Item { value: 42 }");
    assert_eq!(root.explicit.to_string(), "Item { value: hello }");
    assert_eq!(root.nested.to_string(), "Message.Value { 0: Message.Value { 0: 17 } }");
    assert!(matches!(root.nested, Message::Value(Message::Value(17))));
}
EOF
"$heavy" cargo test --offline --manifest-path "$scratch/Cargo.toml"
refuse() {
    local case=$1 edit=$2 reason=$3
    jq -c "$edit" "$scratch/facts.json" > "$scratch/$case.json"
    manifest "$scratch/$case.json" "$scratch/$case.manifest.json"
    if (cd "$ws" && "$converter" --manifest "$scratch/$case.manifest.json" "$scratch/$case.rs" generic_probe.Root) 2> "$scratch/$case.stderr"; then
        echo "accepted contradictory generic header: $case" >&2; exit 1
    fi
    grep "$reason" "$scratch/$case.stderr"
    test ! -e "$scratch/$case.rs"
}
refuse wrong_default '(.contracts[] | select(.caller=="generic_probe.Item") | .generics[0].default_ty.spell) = "bool"' 'generic parameter default disagrees with checked type'
refuse wrong_trait '(.contracts[] | select(.caller=="generic_probe.Item") | .generics[0].bounds[0].path.hops[0].id_lo) += 1' 'generic bound lacks an exact checked trait declaration identity'
