#!/usr/bin/env bash
# Real checked failure scopes, including a fail that lands without a Raise terminator.
set -euo pipefail
if (( $# != 6 )); then
  echo 'usage: failure_scopes.sh BLOOD_FACTS BLOOD_SYNTAX NATIVE PINNED_STD RUSTC NEW_OUT' >&2
  exit 2
fi
facts=$(realpath "$1"); syntax=$(realpath "$2"); native=$(realpath "$3")
std=$(realpath "$4"); rustc=$(realpath "$5")
mkdir "$6"; out=$(realpath "$6"); ws=$out/ws
mkdir -p "$ws/app"
cp -R "$std" "$ws/std"
file=app/catch_probe.blood
cp "$(dirname "$0")/failure_scope_probe.blood" "$ws/$file"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
"$syntax" "$ws/$file" "$file" > "$out/syntax.json"
"$facts" "$ws" "$out/db" "$file" > "$out/facts.json"
"$native" "$ws/$file" "$out/syntax.json" "$out/facts.json" "$out/converted.rs" \
  catch_probe.catch_both catch_probe.catch_one catch_probe.catch_local catch_probe.catch_try_block catch_probe.catch_loop \
  catch_probe.indexed_prefix
{
  cat "$out/converted.rs"
  cat <<'RS'
#[test]
fn checked_scoped_handlers() {
    assert_eq!(catch_both(12), 14);
    assert_eq!(catch_both(99), 101);
    assert_eq!(catch_both(9), 10);
    assert!(matches!(catch_one(150), Ok(150)));
    assert!(matches!(catch_one(9), Err(TooSmall { number: 9 })));
    assert_eq!(catch_local(99), 99);
    assert_eq!(catch_local(101), 101);
    assert_eq!(catch_try_block(100), Some(101));
    assert_eq!(catch_try_block(101), None);
    assert_eq!(catch_loop(100), (10..50).sum());
    let values = vec!["unused".to_owned(), "😀 check".to_owned()];
    assert!(indexed_prefix(&values, 1, "😀 "));
    assert!(!indexed_prefix(&values, 1, "other"));
    assert!(indexed_prefix(&values, 1, ""));
    assert_eq!(values[1], "😀 check");
}
RS
} > "$out/probe.rs"
"$rustc" --edition 2024 --test "$out/probe.rs" -o "$out/probe"
"$out/probe"

jq '.expressions |= map(select((.caller == "catch_probe.catch_local" and .phase == "checked" and
  .kind == "fill" and .args[0].ty == "catch_probe.TooBig") | not))' \
  "$out/facts.json" > "$out/missing_caught_fill.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/missing_caught_fill.json" "$out/missing_caught_fill.rs" \
    catch_probe.catch_local > "$out/missing_caught_fill.stdout" 2> "$out/missing_caught_fill.stderr"; then
  echo 'unexpectedly accepted missing_caught_fill' >&2
  exit 1
fi
test ! -e "$out/missing_caught_fill.rs"
test -s "$out/missing_caught_fill.stderr"
echo 'refused missing_caught_fill'

jq '(.expressions[] | select(.caller == "catch_probe.indexed_prefix" and .phase == "checked"
  and .callee == "std.text.starts_with") | .args[0].lent) = true' \
  "$out/facts.json" > "$out/lent_predicate.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/lent_predicate.json" "$out/lent_predicate.rs" \
    catch_probe.indexed_prefix > "$out/lent_predicate.stdout" 2> "$out/lent_predicate.stderr"; then
  echo 'unexpectedly accepted lent_predicate' >&2
  exit 1
fi
test ! -e "$out/lent_predicate.rs"
test -s "$out/lent_predicate.stderr"
echo 'refused lent_predicate'
