#!/bin/bash
# End-to-end real compiler facts; no synthetic evidence on the success path.
set -eu
if [ "$#" != 2 ]; then
    printf '%s\n' 'usage: convert_entry.sh /absolute/blood2rs /absolute/fresh-output-tree' >&2
    exit 2
fi
b2r=$1
root=$2
mkdir "$root"
mkdir -p "$root/project/app/src" "$root/empty-package-cache"
export BLOOD2RS_PKG_CACHE="$root/empty-package-cache"
project="$root/project"
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app"] }' > "$project/workspace.blood"
printf '%s\n' 'Lock { deps: [] }' > "$project/package.lock"
printf '%s\n' 'Package { name: "example", version: "0.1.0", entry: "example.main" }' > "$project/app/package.blood"
printf '%s\n' 'namespace example' 'pub fn main() -> u8 { answer() }' > "$project/app/src/main.blood"
printf '%s\n' 'namespace example' 'pub fn answer() -> u8 { 17u8 }' > "$project/app/src/answer.blood"
printf '%s\n' 'namespace unrelated' 'pub fn other(x: u8) -> u8 { x }' > "$project/app/src/unused.blood"

"$b2r" convert "$project" --entry example.main --out "$root/converted" --build
cmp "$project/workspace.blood" "$root/converted/.blood2rs/original-workspace.blood"
cmp "$project/package.lock" "$root/converted/.blood2rs/workspace/package.lock"
test -d "$root/converted/.blood2rs/pkg-cache"
grep -F 'members: ["std", "app"]' "$root/converted/.blood2rs/workspace/workspace.blood"
result=0
"$root/converted/target/debug/blood2rs-output" || result=$?
test "$result" = 17
jq -e '.source_files == 2 and .entry_closure.needed_declarations == 2 and .entry_closure.emitted_declarations == 2 and .entry_closure.refused_declarations == 0' "$root/converted/audit.json"
if grep -l 'app/src/unused.blood' "$root/converted/.blood2rs/"facts-*.json; then
    printf '%s\n' 'unreached source unexpectedly imported' >&2
    exit 1
fi

result=0
"$b2r" convert "$project" --entry unrelated.other --out "$root/refused" > "$root/refusal.stdout" 2> "$root/refusal.stderr" || result=$?
test "$result" = 1
test ! -e "$root/refused/src/main.rs"
test ! -e "$root/refused/Cargo.toml"
grep -E 'app/src/unused.blood:[0-9]+-[0-9]+: unsupported executable entry signature;' "$root/refusal.stderr"
jq -e '.entry_closure.refused_declarations == 1 and .entry_closure.refusals_by_reason[0].classification == "root_cause"' "$root/refused/audit.json"
