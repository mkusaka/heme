#!/usr/bin/env bash
# Controls for executable receipt selection without a Cargo build.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/bir-test-cargo-receipt.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
out=$(realpath "$work")'/generated with spaces'
mkdir -p "$out/src" "$out/target/custom"
exe="$out/target/custom/blood2rs-output"
printf '#!/bin/sh\nexit 17\n' > "$exe"
chmod +x "$exe"
receipt=$out/cargo-build.jsonl
jq=${JQ:-jq}
"$jq" -nc --arg src "$out/src/main.rs" --arg exe "$exe" '{reason:"compiler-artifact",target:{name:"blood2rs-output",kind:["bin"],src_path:$src},executable:$exe}' > "$work/artifact.json"
printf '%s\n' '{"reason":"build-finished","success":true}' > "$work/finished.json"

expect_refusal() {
    if bash "$here/cargo-artifact.sh" "$out" > "$work/selected" 2> "$work/error"; then
        echo "Unexpected executable selection for $1" >&2
        exit 1
    fi
    test ! -s "$work/selected"
    test -s "$work/error"
}

awk '1' "$work/artifact.json" "$work/finished.json" > "$receipt"
if ! selected=$(bash "$here/cargo-artifact.sh" "$out") || [[ $selected != "$exe" ]]; then
    printf 'Cargo receipt did not resolve the unique expected executable\n' >&2
    exit 1
fi
for invalid in null '""' '7'; do
    "$jq" -c --argjson bad "$invalid" '.executable = $bad' "$work/artifact.json" > "$work/invalid.json"
    awk '1' "$work/artifact.json" "$work/invalid.json" "$work/finished.json" > "$receipt"
    expect_refusal "ambiguous target with unusable executable ($invalid)"
done
awk '1' "$work/artifact.json" "$work/artifact.json" "$work/finished.json" > "$receipt"
expect_refusal 'duplicate target'
awk '1' "$work/artifact.json" > "$receipt"
expect_refusal 'missing build completion'
printf '%s\n' '{"reason":"build-finished","success":false}' > "$work/failed.json"
awk '1' "$work/artifact.json" "$work/failed.json" > "$receipt"
expect_refusal 'failed build completion'
awk '1' "$work/artifact.json" "$work/failed.json" "$work/finished.json" > "$receipt"
expect_refusal 'contradictory build completions'

outside="$out/other-executable"
cp -p "$exe" "$outside"
alias="$out/target/custom/alias"
ln -s "$exe" "$alias"
for invalid_path in "$outside" "$alias"; do
    "$jq" -c --arg exe "$invalid_path" '.executable = $exe' "$work/artifact.json" > "$work/invalid.json"
    awk '1' "$work/invalid.json" "$work/finished.json" > "$receipt"
    expect_refusal "path outside Cargo's canonical target artifacts ($invalid_path)"
done
printf '%s\n' 'Cargo receipt oracle: one selected executable and nine refusal controls passed'
