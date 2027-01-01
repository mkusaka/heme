#!/bin/bash
# Run through the shared heavy wrapper.
set -euo pipefail
if [ "$#" != 5 ]; then
    echo 'usage: variant_tags.sh BLOOD-FACTS BLOOD-SYNTAX BLOOD2RS RUSTC FRESH-DIRECTORY' >&2
    exit 2
fi
facts=$1 syntax=$2 converter=$3 rustc=$4 work=$5
fixture=$(cd "$(dirname "$0")" && pwd)/variant_tags.blood
mkdir "$work"
work=$(cd "$work" && pwd)
mkdir "$work/workspace"
cp "$fixture" "$work/workspace/"
printf '%s\n' 'Package { name: "variant-tags", entry: "variant_tags.main", caps: [] }' > "$work/workspace/package.blood"
git -C "$work/workspace" init -q
(
    cd "$work/workspace"
    blood check --offline --all-errors --db "$work/check-db"
    "$syntax" variant_tags.blood variant_tags.blood > "$work/syntax.json"
    "$facts" "$PWD" "$work/facts-db" --batch variant_tags.blood > "$work/raw.jsonl"
)
jq -es '[.[] | select(.kind=="facts") | .report] | if length==1 then .[0] else error("expected one facts report") end' \
    "$work/raw.jsonl" > "$work/facts.json"
source=$work/workspace/variant_tags.blood
root=variant_tags.tag_code
"$converter" "$source" "$work/syntax.json" "$work/facts.json" "$work/generated.rs" "$root"
printf '%s\n' '#[path = "generated.rs"] mod generated;' \
    'fn main() {' \
    '    use generated::{tag_code, State};' \
    '    assert_eq!(tag_code(&State::Count(4)), 1);' \
    '    assert_eq!(tag_code(&State::Change { value: 5 }), 2);' \
    '    assert_eq!(tag_code(&State::Idle), 3);' \
    '}' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
# A missing variant cannot silently turn into a Rust binding or wildcard.
jq '(.patterns[] | select(.kind=="variant" and .name==".Count") | .name) = ".Unknown"' \
    "$work/syntax.json" > "$work/unknown-variant.json"
set +e
"$converter" "$source" "$work/unknown-variant.json" "$work/facts.json" "$work/refused.rs" "$root" 2> "$work/negative.log"
rc=$?
set -e
[ "$rc" = 1 ] && [ ! -e "$work/refused.rs" ] && grep -E 'variant_tags\.tag_code:variant_tags\.blood:[0-9]+-[0-9]+: unresolved pattern \.Unknown' "$work/negative.log"
