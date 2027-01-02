#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: stored_views.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 work=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/stored_view_probe.blood
cp "$here/stored_view_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$work/raw.jsonl" > "$work/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$work/syntax.json"
roots=(stored_view_probe.text_cursor stored_view_probe.byte_cursor)
"$converter" "$ws/$rel" "$work/syntax.json" "$work/facts.json" "$work/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generated "$work/generated.rs" -o "$work/libgenerated.rlib"
cat > "$work/check.rs" <<'EOF'
fn main() {
    let input = String::from("sample");
    let p = generated::text_cursor(&input);
    assert_eq!((p.text, p.start), ("sample", 7));
    assert!(std::ptr::eq(p.text, input.as_str()));
    let input = vec![4, 9];
    let p = generated::byte_cursor(&input);
    assert_eq!((p.bytes, p.offset), (input.as_slice(), 1));
    assert!(std::ptr::eq(p.bytes, input.as_slice()));
}
EOF
"$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/check.rs" -o "$work/check"
"$work/check"
cat > "$work/dangling.rs" <<'EOF'
fn main() {
    let cursor = {
        let input = String::from("sample");
        generated::text_cursor(&input)
    };
    println!("{}", cursor.text);
}
EOF
if "$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/dangling.rs" -o "$work/dangling" 2> "$work/dangling.stderr"; then
    echo 'stored view outlived its input' >&2
    exit 1
fi
grep 'does not live long enough' "$work/dangling.stderr"
refuse() {
    local label=$1 edit=$2 reason=$3
    jq -c "$edit" "$work/facts.json" > "$work/$label.json"
    if "$converter" "$ws/$rel" "$work/syntax.json" "$work/$label.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory stored view facts: $label" >&2
        exit 1
    fi
    grep "$reason" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse lost_lender '(.checked_bodies[] | select(.caller=="stored_view_probe.text_cursor") | .loans) = []' 'checked direct single-lender constructor'
refuse wrong_temp '(.expressions[] | select(.caller=="stored_view_probe.byte_cursor" and .phase=="checked" and .kind=="make_struct") | .args[0].temp) = 0' 'checked direct single-lender constructor'
if "$converter" "$ws/$rel" "$work/syntax.json" "$work/facts.json" "$work/caller.rs" stored_view_probe.caller 2> "$work/caller.stderr"; then
    echo 'accepted ordinary calls without lender propagation' >&2
    exit 1
fi
grep 'stored-view calls require end-to-end lender propagation' "$work/caller.stderr"
test ! -e "$work/caller.rs"
