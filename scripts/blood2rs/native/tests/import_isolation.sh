#!/bin/bash
# A malformed checked body must not poison a good body in the same file.
set -euo pipefail
if [ "$#" != 5 ]; then
    echo 'usage: import_isolation.sh BLOOD-FACTS BLOOD-SYNTAX BLOOD2RS RUSTC FRESH-DIRECTORY' >&2
    exit 2
fi
facts=$1 syntax=$2 converter=$3 rustc=$4 work=$5
mkdir "$work"
work=$(cd "$work" && pwd)
workspace=$work/workspace
mkdir "$workspace"
git -C "$workspace" init -q
printf '%s\n' 'Package { name: "body-scope", entry: "body_scope.independent" }' > "$workspace/package.blood"
printf '%s\n' 'namespace body_scope' \
    'pub fn called(x: u64) -> u64 { x }' \
    'pub fn dependent(x: u64) -> u64 { called(x) }' \
    'pub fn independent() -> u64 { 17u64 }' > "$workspace/program.blood"
(
    cd "$workspace"
    "$facts" "$workspace" "$work/facts-db" --batch program.blood > "$work/raw.jsonl"
    "$syntax" program.blood program.blood > "$work/syntax.json"
)
jq -es '[.[] | select(.kind == "facts") | .report] | if length == 1 then .[0] else error("facts envelope count") end' "$work/raw.jsonl" > "$work/facts.json"
sha() { shasum -a 256 "$@" | cut -d ' ' -f 1; }
workspace_map=$(jq -cnS --arg pkg "$(sha "$workspace/package.blood")" --arg src "$(sha "$workspace/program.blood")" '{"package.blood": $pkg, "program.blood": $src}')
workspace_hash=$(printf %s "$workspace_map" | sha)
manifest() {
    jq -n --arg workspace "$workspace" --arg wh "$workspace_hash" --arg reader "$(sha "$facts")" \
        --arg syntax "$work/syntax.json" --arg sh "$(sha "$work/syntax.json")" --arg facts "$1" --arg fh "$(sha "$1")" '
        {version: 1, workspace_root: $workspace, workspace_sha256: $wh, exporter_sha256: $reader,
         files: [{relative: "program.blood", source: ($workspace + "/program.blood"), syntax: $syntax,
                  syntax_sha256: $sh, facts: $facts, facts_sha256: $fh}]}'
}
manifest "$work/facts.json" > "$work/manifest.json"
"$converter" --manifest "$work/manifest.json" "$work/whole.rs" body_scope.dependent body_scope.independent
"$rustc" --edition=2024 --crate-type lib "$work/whole.rs" -o "$work/whole.rlib"

jq -e 'if ([.place_graphs[] | select(.caller == "body_scope.called" and .phase == "checked")] | length) != 1
       then error("missing checked body to mutate")
       else (.place_graphs[] | select(.caller == "body_scope.called" and .phase == "checked") | .facts_complete) = false
       end' "$work/facts.json" > "$work/refused-facts.json"
manifest "$work/refused-facts.json" > "$work/refused-manifest.json"
"$converter" --audit "$work/refused-manifest.json" "$work/independent.json" body_scope.independent
jq -e '.emission_ok and .emitted == ["body_scope.independent"]' "$work/independent.json"
"$converter" --manifest "$work/refused-manifest.json" "$work/independent.rs" body_scope.independent
"$rustc" --edition=2024 --crate-type lib "$work/independent.rs" -o "$work/independent.rlib"
rc=0
"$converter" --manifest "$work/refused-manifest.json" "$work/unemittable.rs" body_scope.dependent 2> "$work/refused.stderr" || rc=$?
test "$rc" = 2
test ! -e "$work/unemittable.rs"
grep -F 'facts identity mismatch program.blood' "$work/refused.stderr"
rc=0
"$converter" --audit "$work/refused-manifest.json" "$work/affected.json" body_scope.dependent body_scope.independent || rc=$?
test "$rc" = 1
jq -e '
    .entry_closure.needed_declarations == 3 and .entry_closure.emitted_declarations == 1 and
    (.entry_closure.refusals | any(.item == "body_scope.called" and .classification == "root_cause")) and
    (.entry_closure.refusals | any(.item == "body_scope.dependent" and .classification == "consequence")) and
    (.diagnostics | any(.item == "body_scope.called" and .file == "program.blood" and .end > .start))
' "$work/affected.json"
