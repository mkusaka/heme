#!/bin/bash
# Run through the shared heavy wrapper.
set -euo pipefail
[ "$#" = 5 ] || { echo 'usage: text_slice_lend.sh FACTS SYNTAX CONVERTER RUSTC FRESH-DIRECTORY' >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
source "$here/checked_fixture.sh"
converter=$3 rustc=$4 work=$5
case "$work" in /*) ;; *) work=$PWD/$work ;; esac
prepare_checked_fixture "$1" "$2" "$work" "$here/text_slice_lend.blood" text_slice_lend flat
roots=(text_slice_lend.pass text_slice_lend.keep text_slice_lend.keep_temporary)
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
printf '%s\n' '#[path = "generated.rs"] mod generated;' 'fn main() {' \
    '    assert!(generated::pass("é"));' \
    '    assert!(!generated::pass("a"));' \
    '    assert!(generated::keep("é"));' \
    '    assert!(generated::keep_temporary());' \
    '}' > "$work/consumer.rs"
"$rustc" --edition=2024 "$work/consumer.rs" -o "$work/consumer"
"$work/consumer"
mutated=$work/bad-lend-result.json
match='select(.caller=="text_slice_lend.pass" and .phase=="checked" and .intrinsic=="lend")'
jq -e "[.expressions[] | $match] | length==1" "$work/facts.json" > /dev/null
jq "(.expressions[] | $match | .result_temp)=999999" "$work/facts.json" > "$mutated"
jq --arg path "$mutated" --arg sha "$(fixture_sha "$mutated")" \
    '.files[0].facts=$path | .files[0].facts_sha256=$sha' "$work/manifest.json" > "$work/negative-manifest.json"
set +e
"$converter" --manifest "$work/negative-manifest.json" "$work/refused.rs" text_slice_lend.pass 2> "$work/negative.log"
rc=$?
set -e
[ "$rc" = 1 ] && [ ! -e "$work/refused.rs" ] && grep -E 'text_slice_lend\.pass:text_slice_lend\.blood:[0-9]+-[0-9]+: text slice lend lacks' "$work/negative.log"
