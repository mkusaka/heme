#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: sibling_default_calls.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
cp "$here"/sibling_default_{probe,provider}.blood "$ws/app/"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
git -C "$ws" init -q
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
rel=(app/sibling_default_probe.blood app/sibling_default_provider.blood std/bytes.blood)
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
        --argjson probe "$(file_row "${rel[0]}" "$1")" --argjson provider "$(file_row "${rel[1]}" "${3:-$work/sibling_default_provider.blood.facts.json}")" \
        --argjson bytes "$(file_row "${rel[2]}" "$work/bytes.blood.facts.json")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$fd,semantic_exporter_sha256:$fd,syntax_exporter_sha256:$sd,files:[$probe,$provider,$bytes]}' > "$2"
}
original=$work/sibling_default_probe.blood.facts.json
manifest "$original" "$work/manifest.json"
root='sibling_default_probe.a checked default can call a private namespace sibling'
(cd "$ws" && "$converter" --manifest "$work/manifest.json" "$work/generated.rs" "$root")
"$heavy" rustc --edition=2024 --test "$work/generated.rs" -o "$work/generated-tests"
"$work/generated-tests"
jq -c '(.contracts[] | select(.caller=="sibling_default_probe.Label") | .values[] | select(.kind=="call" and .path.hops[0].name=="sibling_default_probe.measured") | .path.hops[0].id_lo) += 1' "$original" > "$work/contradiction.json"
manifest "$work/contradiction.json" "$work/contradiction.manifest.json"
if (cd "$ws" && "$converter" --manifest "$work/contradiction.manifest.json" "$work/refused.rs" "$root") 2> "$work/refused.stderr"; then
    echo 'accepted a sibling call whose Contract target ID was changed' >&2
    exit 1
fi
grep 'field default requires' "$work/refused.stderr"
test ! -e "$work/refused.rs"
jq -c '(.expressions[] | select(.caller=="sibling_default_probe.MARK" and .kind=="literal") | .literal_bits) += 1' "$work/sibling_default_provider.blood.facts.json" > "$work/wrong-width-value.json"
manifest "$original" "$work/wrong-width-value.manifest.json" "$work/wrong-width-value.json"
if (cd "$ws" && "$converter" --manifest "$work/wrong-width-value.manifest.json" "$work/wrong-width-value.rs" "$root") 2> "$work/wrong-width-value.stderr"; then
    echo 'accepted a narrow integer whose checked value differed from the source' >&2
    exit 1
fi
grep 'field default requires' "$work/wrong-width-value.stderr"
test ! -e "$work/wrong-width-value.rs"
jq -c '(.contracts[] | select(.caller=="sibling_default_probe.Label") | .values[] | select(.kind=="call" and .path.hops[0].name=="std.bytes.Bytes.new") | .path.hops[0].sig_hash) = "wrong"' "$original" > "$work/wrong-byte-call.json"
manifest "$work/wrong-byte-call.json" "$work/wrong-byte-call.manifest.json"
if (cd "$ws" && "$converter" --manifest "$work/wrong-byte-call.manifest.json" "$work/wrong-byte-call.rs" "$root") 2> "$work/wrong-byte-call.stderr"; then
    echo 'accepted an empty byte constructor without a matching Contract signature' >&2
    exit 1
fi
grep 'field default requires' "$work/wrong-byte-call.stderr"
test ! -e "$work/wrong-byte-call.rs"
jq -c '(.declarations[] | select(.caller=="sibling_default_probe.ORIGIN" and .phase=="checked") | .result) = "u64"' "$work/sibling_default_provider.blood.facts.json" > "$work/wrong-copy-result.json"
manifest "$original" "$work/wrong-copy-result.manifest.json" "$work/wrong-copy-result.json"
if (cd "$ws" && "$converter" --manifest "$work/wrong-copy-result.manifest.json" "$work/wrong-copy-result.rs" "$root") 2> "$work/wrong-copy-result.stderr"; then
    echo 'accepted an aggregate constant with contradictory initializer facts' >&2
    exit 1
fi
grep 'field default requires' "$work/wrong-copy-result.stderr"
test ! -e "$work/wrong-copy-result.rs"
