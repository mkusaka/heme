#!/usr/bin/env bash
# Probe facts must come from ownership_default_probe.blood under app/probe.blood.
set -euo pipefail
if (( $# != 6 )); then
    echo 'usage: ownership_default.sh NATIVE SOURCE SYNTAX FACTS RUNTIME_TARGET NEW_OUT' >&2
    exit 2
fi
native=$(realpath "$1"); source_file=$(realpath "$2"); syntax=$(realpath "$3"); facts=$(realpath "$4")
target=$(realpath "$5"); out="$6"
runtime=$(cd "$(dirname "$0")/../../../.." && pwd)/crates/heme-rt
mkdir "$out"
cd "$out"
"$native" "$source_file" "$syntax" "$facts" generated.rs app.tail_default app.stored_default app.passed_default
cat > harness.rs <<'RS'
#[path = "generated.rs"]
mod generated;

#[test]
fn checked_default_routes() {
    let parse: [(fn(&Vec<String>, u64) -> u64, u64); 3] = [
        (generated::tail_default, 31),
        (generated::stored_default, 93),
        (generated::passed_default, 47),
    ];
    let items = vec!["ignored".into(), "42".into(), "malformed".into(), "18446744073709551616".into()];
    for (f, fallback) in parse {
        assert_eq!(f(&items, 0), 42);
        assert_eq!(f(&items, 1), fallback);
        assert_eq!(f(&items, 2), fallback);
    }
}
RS
cat > Cargo.toml <<EOF
[workspace]
[package]
name = "ownership-default-smoke"
version = "0.0.0"
edition = "2024"
[dependencies]
heme-rt = { path = "$runtime" }
[[test]]
name = "ownership_default"
path = "harness.rs"
EOF
cargo test --offline --target-dir "$target" --test ownership_default

reject() {
    if "$native" "$source_file" "$syntax" "$1" refused.rs app.passed_default 2> "$1.stderr"; then
        echo "accepted corrupt checked facts: $1" >&2
        return 1
    fi
    test ! -e refused.rs
    grep -F 'direct indexed parse_u64 view lacks exact transient/default authority' "$1.stderr"
}

jq '.access_body_kinds += [.access_body_kinds[] | select(.caller == "app.passed_default")]' "$facts" > duplicate-access.json
reject duplicate-access.json

# Remove only the transfer proving the join read whose temp feeds the call.
jq '
  [.expressions[] | select(.caller == "app.passed_default" and .phase == "checked" and .callee == "app.update") | .args[1].temp] as $args |
  [.expressions[] | select(.caller == "app.passed_default" and .phase == "checked" and .kind == "read" and .result_temp == $args[0]) | .op] as $reads |
  if ($args | length) != 1 or ($reads | length) != 1 or $reads[0] == null then error("no unique consumer read") else . end |
  (.place_graphs[] | select(.caller == "app.passed_default") | .transfers) |= map(select(.op != $reads[0]))
' "$facts" > missing-join-read.json
reject missing-join-read.json
