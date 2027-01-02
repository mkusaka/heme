#!/bin/bash
# Run through the shared heavy wrapper.
set -euo pipefail
[ "$#" = 5 ] || { echo 'usage: collection_lengths.sh FACTS SYNTAX CONVERTER RUSTC FRESH-DIRECTORY' >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
source "$here/checked_fixture.sh"
converter=$3 rustc=$4 work=$5
case "$work" in /*) ;; *) work=$PWD/$work ;; esac
prepare_checked_fixture "$1" "$2" "$work" "$here/collection_lengths.blood" collection_lengths flat
roots=(collection_lengths.text_bytes collection_lengths.slice_items collection_lengths.fixed_items collection_lengths.nominal_field)
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
printf '%s\n' '#[path = "generated.rs"] mod generated;' 'fn main() {' \
    '    assert_eq!(generated::text_bytes("é"), 2);' \
    '    assert_eq!(generated::slice_items(&[1, 2, 3, 4]), 4);' \
    '    assert_eq!(generated::fixed_items(&[7, 8, 9]), 3);' \
    '    assert_eq!(generated::nominal_field(&generated::HasLength { len: 39 }), 39);' \
    '}' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
mutated=$work/duplicate-checked.json
jq --arg root collection_lengths.slice_items '.expressions += [.expressions[] | select(.caller==$root and .phase=="checked" and .intrinsic=="slice_len")]' \
    "$work/facts.json" > "$mutated"
jq --arg path "$mutated" --arg sha "$(fixture_sha "$mutated")" \
    '.files[0].facts=$path | .files[0].facts_sha256=$sha' "$work/manifest.json" > "$work/negative-manifest.json"
set +e
"$converter" --manifest "$work/negative-manifest.json" "$work/refused.rs" collection_lengths.slice_items 2> "$work/negative.log"
rc=$?
set -e
[ "$rc" = 1 ] && [ ! -e "$work/refused.rs" ] && grep -E 'collection_lengths\.slice_items:collection_lengths\.blood:[0-9]+-[0-9]+: collection property lacks' "$work/negative.log"
