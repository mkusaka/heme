#!/bin/bash
# Run through the shared heavy wrapper.
set -euo pipefail
[ "$#" = 5 ] || { echo 'usage: const_storage.sh FACTS SYNTAX CONVERTER RUSTC FRESH-DIRECTORY' >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
source "$here/checked_fixture.sh"
converter=$3 rustc=$4 work=$5
case "$work" in /*) ;; *) work=$PWD/$work ;; esac
prepare_checked_fixture "$1" "$2" "$work" "$here/const_storage.blood" const_storage
roots=(const_storage.table const_storage.number)
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
jq -e '.emission_ok and .constant_value_clones == 1' "$work/audit.json" > /dev/null
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
printf '%s\n' '#[path = "generated.rs"] mod generated;' \
    'fn main() {' \
    '    let mut first = generated::table();' \
    '    first[0].0.push('"'!'"');' \
    '    assert_eq!(generated::table()[0], ("alpha".into(), 11));' \
    '    assert_eq!(generated::table()[1], ("beta".into(), 12));' \
    '    assert_eq!(generated::number(), 18);' \
    '}' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
# Actual Access is required even when typed/checked declaration rows agree.
mutated=$work/incomplete.json
jq -e '[.access_body_kinds[] | select(.caller=="const_storage.TABLE" and .facts_complete==true)] | length==1' "$work/facts.json" > /dev/null
jq '(.access_body_kinds[] | select(.caller=="const_storage.TABLE") | .facts_complete)=false' \
    "$work/facts.json" > "$mutated"
jq --arg path "$mutated" --arg sha "$(fixture_sha "$mutated")" \
    '.files[0].facts=$path | .files[0].facts_sha256=$sha' "$work/manifest.json" > "$work/negative-manifest.json"
set +e
"$converter" --manifest "$work/negative-manifest.json" "$work/refused.rs" const_storage.TABLE 2> "$work/negative.log"
rc=$?
set -e
[ "$rc" = 1 ] && [ ! -e "$work/refused.rs" ] && grep -E 'const_storage\.TABLE:app/const_storage\.blood:[0-9]+-[0-9]+: runtime constant initializer needs exact complete' "$work/negative.log"
