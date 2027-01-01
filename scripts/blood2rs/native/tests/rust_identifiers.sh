#!/bin/bash
# Caller runs this test through the shared heavy wrapper.
set -euo pipefail
if [ "$#" != 5 ]; then
    echo 'usage: rust_identifiers.sh BLOOD-FACTS BLOOD-SYNTAX BLOOD2RS RUSTC FRESH-DIRECTORY' >&2
    exit 2
fi
facts=$1 syntax=$2 converter=$3 rustc=$4 work=$5
fixture=$(cd "$(dirname "$0")" && pwd)/rust_identifiers.blood
mkdir "$work"
work=$(cd "$work" && pwd)
mkdir "$work/workspace"
cp "$fixture" "$work/workspace/"
printf '%s\n' 'Package { name: "rust-identifiers", entry: "rust_identifiers.main", caps: [] }' > "$work/workspace/package.blood"
git -C "$work/workspace" init -q
(
    cd "$work/workspace"
    blood check --offline --all-errors --db "$work/check-db"
    "$syntax" rust_identifiers.blood rust_identifiers.blood > "$work/syntax.json"
    "$facts" "$PWD" "$work/facts-db" --batch rust_identifiers.blood > "$work/raw.jsonl"
)
jq -es '[.[] | select(.kind=="facts") | .report] | if length==1 then .[0] else error("expected one facts report") end' \
    "$work/raw.jsonl" > "$work/facts.json"
source=$work/workspace/rust_identifiers.blood
root=rust_identifiers.check_names
sha() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
rows=$(jq -Scn --arg fixture "$(sha "$source")" --arg package "$(sha "$work/workspace/package.blood")" \
    '{"rust_identifiers.blood":$fixture,"package.blood":$package}')
if [ -f "$work/workspace/package.lock" ]; then
    rows=$(jq -Sc --arg lock "$(sha "$work/workspace/package.lock")" '. + {"package.lock":$lock}' <<< "$rows")
fi
workspace_sha=$(printf '%s' "$rows" | shasum -a 256 | cut -d ' ' -f 1)
jq -n --arg ws "$work/workspace" --arg digest "$workspace_sha" \
    --arg fe "$(sha "$facts")" --arg se "$(sha "$syntax")" \
    --arg source "$source" --arg facts "$work/facts.json" --arg syntax "$work/syntax.json" \
    --arg fd "$(sha "$work/facts.json")" --arg sd "$(sha "$work/syntax.json")" \
    '{version:1,workspace_root:$ws,workspace_sha256:$digest,exporter_sha256:$fe,syntax_exporter_sha256:$se,
      files:[{relative:"rust_identifiers.blood",source:$source,facts:$facts,syntax:$syntax,facts_sha256:$fd,syntax_sha256:$sd}]}' > "$work/manifest.json"
"$converter" --audit "$work/manifest.json" "$work/audit.json" "$root"
jq -e '.emission_ok and (.emitted | length == 3)' "$work/audit.json" > /dev/null
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "$root"
# Compile a separate consumer, leaving the converter output unchanged.
printf '%s\n' '#[path = "generated.rs"] mod generated;' \
    'fn main() { assert_eq!(generated::check_names(&generated::KeywordFields {' \
    '    _b2r_id_crate: 4, _b2r_id__b2r_id_crate: 8, r#abstract: 16,' \
    '}, 32), 60); }' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
# Removing the root's own checked receipt must not be masked by any
# emitted-name or module-name lookup. Generate nothing on refusal.
jq --arg root "$root" 'del(.checked_bodies[] | select(.caller==$root))' "$work/facts.json" > "$work/missing-checked.json"
set +e
"$converter" "$source" "$work/syntax.json" "$work/missing-checked.json" "$work/refused.rs" "$root" 2> "$work/negative.log"
rc=$?
set -e
[ "$rc" = 1 ] && [ ! -e "$work/refused.rs" ] && grep -E 'rust_identifiers\.check_names:rust_identifiers\.blood:[0-9]+-[0-9]+: no checked semantic body' "$work/negative.log"
