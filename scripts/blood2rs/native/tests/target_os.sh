#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: target_os.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
cp "$here/target_os_probe.blood" "$ws/app/"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
git -C "$ws" init -q
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
rel=(app/target_os_probe.blood std/os.blood)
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
        --argjson probe "$(file_row "${rel[0]}" "$1")" --argjson os "$(file_row "${rel[1]}" "$2")" \
        '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$fd,semantic_exporter_sha256:$fd,syntax_exporter_sha256:$sd,files:[$probe,$os]}' > "$3"
}
probe=$work/target_os_probe.blood.facts.json
os=$work/os.blood.facts.json
root='target_os_probe.the target forms agree'
manifest "$probe" "$os" "$work/manifest.json"
(cd "$ws" && "$converter" --manifest "$work/manifest.json" "$work/generated.rs" "$root")
"$heavy" rustc --edition=2024 --test "$work/generated.rs" -o "$work/generated-tests"
"$work/generated-tests"
jq -c '(.expressions[] | select(.caller=="target_os_probe.tag" and .phase=="checked" and .kind=="intrinsic") | .intrinsic_total) = false' "$probe" > "$work/wrong-intrinsic.json"
manifest "$work/wrong-intrinsic.json" "$os" "$work/wrong-intrinsic.manifest.json"
jq -c '(.contracts[] | select(.caller=="std.os.Os") | .variants) |= reverse' "$os" > "$work/wrong-variant-order.json"
manifest "$probe" "$work/wrong-variant-order.json" "$work/wrong-variant-order.manifest.json"
refuse() {
    local case=$1 reason=$2
    if (cd "$ws" && "$converter" --manifest "$work/$case.manifest.json" "$work/$case.rs" "$root") 2> "$work/$case.stderr"; then
        echo "accepted contradictory target proof: $case" >&2
        exit 1
    fi
    grep "$reason" "$work/$case.stderr"
    test ! -e "$work/$case.rs"
}
refuse wrong-intrinsic 'target_os'
refuse wrong-variant-order 'target OS enum variants disagree'
