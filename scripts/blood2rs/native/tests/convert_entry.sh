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
if [ -n "${BLOOD2RS_NATIVE_LINK:-}" ]; then
    printf '%s\n' 'Package { name: "example", version: "0.1.0", entry: "example.main", ffi: Ffi { symbols: ["probe_value"], common: Link { c_sources: ["probe.c"] } } }' > "$project/app/package.blood"
    printf '%s\n' 'unsigned int probe_value(void) { return 17; }' > "$project/app/probe.c"
else
    printf '%s\n' 'Package { name: "example", version: "0.1.0", entry: "example.main" }' > "$project/app/package.blood"
fi
printf '%s\n' 'namespace example' 'pub fn main() -> u8 { answer() }' > "$project/app/src/main.blood"
printf '%s\n' 'namespace example' 'pub fn answer() -> u8 { 17u8 }' > "$project/app/src/answer.blood"
printf '%s\n' 'namespace unrelated' 'pub fn other(x: u8) -> u8 { x }' > "$project/app/src/unused.blood"

"$b2r" convert "$project" --route source --entry example.main --out "$root/converted" --build
cmp "$project/workspace.blood" "$root/converted/.blood2rs/original-workspace.blood"
cmp "$project/package.lock" "$root/converted/.blood2rs/workspace/package.lock"
test -d "$root/converted/.blood2rs/pkg-cache"
grep -F 'members: ["std", "app"]' "$root/converted/.blood2rs/workspace/workspace.blood"
if [ -n "${BLOOD2RS_NATIVE_LINK:-}" ]; then
    cmp "$project/app/probe.c" "$root/converted/.blood2rs/workspace/app/probe.c"
    grep -F 'probe.c' "$root/converted/build.rs"
    find "$root/converted/target" -name '*.o' -path '*/build/*' | grep -q '/build/'
fi
result=0
"$root/converted/target/debug/blood2rs-output" || result=$?
test "$result" = 17
jq -e '.source_files == 2 and .entry_closure.compiler_definitions == 2 and .entry_closure.needed_declarations == 2 and .entry_closure.emitted_declarations == 2 and .entry_closure.refused_declarations == 0' "$root/converted/audit.json"
if grep -l 'app/src/unused.blood' "$root/converted/.blood2rs/"facts-*.json; then
    printf '%s\n' 'unreached source unexpectedly imported' >&2
    exit 1
fi

result=0
"$b2r" convert "$project" --route source --entry unrelated.other --out "$root/refused" > "$root/refusal.stdout" 2> "$root/refusal.stderr" || result=$?
test "$result" = 1
test ! -e "$root/refused/src/main.rs"
test ! -e "$root/refused/Cargo.toml"
test ! -e "$root/refused/build.rs"
grep -E 'app/src/unused.blood:[0-9]+-[0-9]+: unsupported executable entry signature;' "$root/refusal.stderr"
jq -e '.entry_closure.refused_declarations == 1 and .entry_closure.refusals_by_reason[0].classification == "root_cause"' "$root/refused/audit.json"

# A reader with the additive wire must not replace a contradictory DefId
# with a same-spelled target at the otherwise correct compiler anchor.
if jq -e 'any(.references[]; .name == "example.answer" and has("target_lo"))' "$root/converted/.blood2rs/facts-0.json" > /dev/null; then
    export BLOOD2RS_TEST_REAL_FACTS=${BLOOD2RS_FACTS:-$(command -v blood-facts)}
    cat > "$root/wrong-id-reader" <<'SH'
#!/bin/bash
set -euo pipefail
"$BLOOD2RS_TEST_REAL_FACTS" "$@" | jq -c '
    if .kind == "facts" then
        (.report.references[] | select(.name == "example.answer") | .target_lo) += 1
    else . end'
SH
    chmod +x "$root/wrong-id-reader"
    result=0
    BLOOD2RS_FACTS="$root/wrong-id-reader" "$b2r" convert "$project" --route source --entry example.main --out "$root/wrong-id" \
        > "$root/wrong-id.stdout" 2> "$root/wrong-id.stderr" || result=$?
    test "$result" = 2
    test ! -e "$root/wrong-id/src/main.rs"
    grep -E 'app/src/answer.blood:[0-9]+-[0-9]+: required definition lacks a unique compiler contract with the resolved id and anchor' "$root/wrong-id.stderr"
fi
