#!/bin/bash
# Run through the shared heavy wrapper.
set -euo pipefail
[ "$#" = 5 ] || { echo 'usage: anonymous_impls.sh FACTS SYNTAX CONVERTER RUSTC FRESH-DIRECTORY' >&2; exit 2; }
facts=$1 syntax=$2 converter=$3 rustc=$4 work=$5
fixture=$(cd "$(dirname "$0")" && pwd)/anonymous_impls.blood
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir "$ws"
cp "$fixture" "$ws/"
printf '%s\n' 'Package { name: "anonymous-impls", entry: "anonymous_impls.main", caps: [] }' > "$ws/package.blood"
git -C "$ws" init -q
rel=anonymous_impls.blood
(
    cd "$ws"
    blood check --offline --all-errors --db "$work/check-db"
    "$syntax" "$rel" "$rel" > "$work/syntax.json"
    "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
)
jq -es '[.[] | select(.kind=="facts") | .report] | if length==1 then .[0] else error("expected one report") end' "$work/raw.jsonl" > "$work/facts.json"
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
rows=$(jq -Scn --arg rel "$rel" --arg s "$(sha "$ws/$rel")" --arg p "$(sha "$ws/package.blood")" '{($rel):$s,"package.blood":$p}')
if [ -f "$ws/package.lock" ]; then
    rows=$(jq -Sc --arg lock "$(sha "$ws/package.lock")" '.+{"package.lock":$lock}' <<< "$rows")
fi
jq -n --arg ws "$ws" --arg digest "$(printf %s "$rows" | shasum -a 256 | cut -d ' ' -f 1)" \
    --arg rel "$rel" --arg exporter "$(sha "$facts")" --arg st "$work/syntax.json" --arg ft "$work/facts.json" \
    --arg sh "$(sha "$work/syntax.json")" --arg fh "$(sha "$work/facts.json")" \
    '{version:1,workspace_root:$ws,workspace_sha256:$digest,exporter_sha256:$exporter,
      files:[{relative:$rel,source:($ws+"/"+$rel),syntax:$st,facts:$ft,syntax_sha256:$sh,facts_sha256:$fh}]}' > "$work/manifest.json"
root=anonymous_impls.checked_root
"$converter" --audit "$work/manifest.json" "$work/one.json" "$root"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "$root"
printf '%s\n' '#[path = "generated.rs"] mod generated;' 'fn main() { assert_eq!(generated::checked_root(), 42); }' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
set +e
"$converter" --audit "$work/manifest.json" "$work/all.json"
rc=$?
set -e
[ "$rc" = 1 ]
jq -e --arg rel "$rel" '
    [.diagnostics[] | select(.reason=="unsupported trait implementation" and .file==$rel and .start<.end)]
    | length==2 and (map(.item) | unique | length==2)' "$work/all.json" > /dev/null
