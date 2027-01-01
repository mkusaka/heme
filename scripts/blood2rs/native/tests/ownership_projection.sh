#!/usr/bin/env bash
# Use compiler facts from ownership_projection_probe.blood (app/projection.blood).
set -euo pipefail
if (( $# != 6 )); then
    echo 'usage: ownership_projection.sh NATIVE SOURCE SYNTAX FACTS RUSTC NEW_OUT' >&2
    exit 2
fi
native=$(realpath "$1"); source_file=$(realpath "$2"); syntax=$(realpath "$3"); facts=$(realpath "$4")
rustc=$(realpath "$5"); out="$6"
mkdir "$out"
cd "$out"
"$native" "$source_file" "$syntax" "$facts" generated.rs app.starts_after app.starts_at
cat > harness.rs <<'RS'
#[path = "generated.rs"]
mod generated;

#[test]
fn view_index() {
    let items = vec!["wrong".into(), "prefix-one".into(), "two".into()];
    assert!(generated::starts_after(&items, 0, "prefix"));
    assert!(!generated::starts_after(&items, 1, "prefix"));
    let prefixes = vec!["prefix".into(), "two".into()];
    assert!(generated::starts_at(&items, &prefixes, 2, 0));
    assert!(!generated::starts_at(&items, &prefixes, 2, 1));
}
RS
"$rustc" --edition 2024 --test harness.rs -o harness
./harness

reject() {
    if "$native" "$source_file" "$syntax" "$1" refused.rs "${2:-app.starts_after}" 2> "$1.stderr"; then
        echo "accepted corrupt checked facts: $1" >&2
        return 1
    fi
    test ! -e refused.rs
    grep -F 'index of non-Copy value needs checked read access' "$1.stderr"
}

jq '(.access_body_kinds[] | select(.caller == "app.starts_after") | .facts_complete) = false' "$facts" > incomplete-access.json
reject incomplete-access.json
jq '.expressions += [.expressions[] | select(.caller == "app.starts_after" and .phase == "checked" and .kind == "read" and .args[0].local == 0)]' "$facts" > duplicate-read.json
reject duplicate-read.json
jq '
  [.expressions[] | select(.caller == "app.starts_at" and .phase == "checked" and .callee == "std.text.starts_with") | .op] as $ops |
  if ($ops | length) != 1 then error("no unique call") else . end |
  (.checked_bodies[] | select(.caller == "app.starts_at") | .loans) |= map(select(.starts != ("after:" + ($ops[0] | tostring))))
' "$facts" > missing-transient-loan.json
reject missing-transient-loan.json app.starts_at
