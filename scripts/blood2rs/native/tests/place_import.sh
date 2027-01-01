#!/usr/bin/env bash
# Run under heavy; the two reports are produced by the pinned readers.
set -euo pipefail
if [[ $# != 4 ]]; then
    echo 'usage: place_import.sh CONVERTER SYNTAX_READER FACTS_READER SCRATCH_PARENT' >&2
    exit 2
fi
converter=$1 surface=$2 facts=$3
scratch=$(mktemp -d "$4/place-import.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
mkdir "$scratch/source"
cd "$scratch/source"
git init -q
cat > package.blood <<'PACKAGE'
Package {
    name: "place-import-probe"
    entry: "place_import_probe.main"
    caps: []
}
PACKAGE
cat > main.blood <<'BLOOD'
namespace place_import_probe

pub fn choose(flag: bool) -> u8 {
    if flag { 7u8 } else { 9u8 }
}

pub fn main() -> u8 { choose(true) }
BLOOD
"$surface" "$PWD/main.blood" main.blood > "$scratch/syntax.json"
"$facts" "$PWD" "$scratch/db" --batch main.blood > "$scratch/report.jsonl"
jq -ce '.report | select(.source_file=="main.blood")' "$scratch/report.jsonl" > "$scratch/facts.json"
root=place_import_probe.choose
sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
lock_sha=''
if [[ -f package.lock ]]; then lock_sha=$(sha package.lock); fi
workspace_sha=$(jq -cnS --arg main "$(sha main.blood)" --arg package "$(sha package.blood)" --arg lock "$lock_sha" \
    '{"main.blood":$main,"package.blood":$package} + (if $lock=="" then {} else {"package.lock":$lock} end)' |
    tr -d '\n' | shasum -a 256 | cut -d' ' -f1)
jq -n --arg workspace "$PWD" --arg work_sha "$workspace_sha" --arg scratch "$scratch" \
    --arg sem "$(sha "$facts")" --arg syn "$(sha "$surface")" \
    --arg facts_sha "$(sha "$scratch/facts.json")" --arg syntax_sha "$(sha "$scratch/syntax.json")" '
    {version:1,workspace_root:$workspace,workspace_sha256:$work_sha,exporter_sha256:$sem,
     semantic_exporter_sha256:$sem,syntax_exporter_sha256:$syn,files:[
       {relative:"main.blood",source:($workspace+"/main.blood"),facts:($scratch+"/facts.json"),
        syntax:($scratch+"/syntax.json"),facts_sha256:$facts_sha,syntax_sha256:$syntax_sha}]}
' > "$scratch/manifest.json"
"$converter" --audit "$scratch/manifest.json" "$scratch/audit.json" "$root"
jq -e '.emission_ok and (.diagnostics|length==0)' "$scratch/audit.json"
"$converter" --manifest "$scratch/manifest.json" "$scratch/positive.rs" "$root"
rustc --crate-type lib --edition 2024 "$scratch/positive.rs" -o "$scratch/libpositive.rlib"

# Only negative controls alter a report. Neither mutation grants row authority.
jq -ce --arg root "$root" '
    (.place_graphs[] | select(.caller==$root and .phase=="checked")) as $graph |
    .place_graphs += [$graph]
' "$scratch/facts.json" > "$scratch/duplicate.json"
jq -ce --arg root "$root" '
    (.place_graphs[] | select(.caller==$root and .phase=="checked") | .facts_complete) = false
' "$scratch/facts.json" > "$scratch/incomplete.json"
for bad in duplicate incomplete; do
    code=0
    "$converter" "$PWD/main.blood" "$scratch/syntax.json" "$scratch/$bad.json" "$scratch/$bad.rs" "$root" 2> "$scratch/$bad.stderr" || code=$?
    [[ $code == 2 && ! -e $scratch/$bad.rs ]]
    grep -Fx 'facts schema/source identity mismatch or empty facts' "$scratch/$bad.stderr"
done
