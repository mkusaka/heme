#!/usr/bin/env bash
# Exercise fallible defaults with real typed and checked compiler reports.
set -euo pipefail
if (( $# != 7 )); then
  echo 'usage: failure_defaults.sh BLOOD_FACTS BLOOD_SYNTAX NATIVE PINNED_STD RUSTC CARGO_TARGET_PROFILE_DIR NEW_OUT' >&2
  exit 2
fi
facts=$(realpath "$1"); syntax=$(realpath "$2"); native=$(realpath "$3")
std=$(realpath "$4"); rustc=$(realpath "$5"); profile=$(realpath "$6")
# Cargo can shard artifacts into per-crate build directories.
lib_paths=()
while IFS= read -r dir; do lib_paths+=(-L "dependency=$dir"); done < <(find "$profile" -name '*.rlib' -exec dirname {} \; | sort -u)
rt=$(find "$profile" -name 'libheme_rt-*.rlib' -print -quit)
test -n "$rt"
mkdir "$7"; out=$(realpath "$7")
ws=$out/ws
mkdir -p "$ws/app"
cp -R "$std" "$ws/std"
cp "$(dirname "$0")/failure_default_probe.blood" "$ws/app/"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
file=app/failure_default_probe.blood
"$syntax" "$ws/$file" "$file" > "$out/syntax.json"
"$facts" "$ws" "$out/db" "$file" > "$out/facts.json"
"$native" "$ws/$file" "$out/syntax.json" "$out/facts.json" "$out/converted.rs" \
  failure_default_probe.default_to_constant failure_default_probe.default_to_call \
  failure_default_probe.default_return failure_default_probe.parsed_or_none \
  failure_default_probe.search_or_return failure_default_probe.forwarded \
  failure_default_probe.try_one failure_default_probe.default_user \
  failure_default_probe.catch_both failure_default_probe.catch_one failure_default_probe.catch_local \
  failure_default_probe.try_block failure_default_probe.catch_loop failure_default_probe.mixed_default \
  failure_default_probe.nested_option failure_default_probe.structural_default \
  failure_default_probe.clone_option failure_default_probe.remove_or_return
{
  cat "$out/converted.rs"
  cat <<'RS'
#[test]
fn checked_failure_defaults() {
    let input = |word: &str| vec!["skip".to_owned(), word.to_owned()];
    assert_eq!(default_to_constant(&input("42"), 0), 42);
    assert_eq!(default_to_constant(&input("bad"), 0), 17);
    assert_eq!(default_to_constant(&input("18446744073709551616"), 0), 17);
    assert_eq!(default_to_call(&input("42"), 0, u64::MAX), 43);
    assert_eq!(default_to_call(&input("bad"), 0, 20), 23);
    assert_eq!(default_return(&input("42"), 0), 47);
    assert_eq!(default_return(&input("bad"), 0), 3);
    assert_eq!(parsed_or_none("42"), Some(42));
    assert_eq!(parsed_or_none("bad"), None);
    assert_eq!(search_or_return("😀!"), 5);
    assert_eq!(search_or_return("none"), 100);
}
#[test]
fn checked_user_errors() {
    assert!(matches!(try_one(150), Err(TooBig { number: 150 })));
    assert!(matches!(try_one(9), Ok(9)));
    assert!(matches!(forwarded(150), Err(B2rFailure__::First(TooBig { number: 150 }))));
    assert!(matches!(forwarded(9), Err(B2rFailure__::Rest(TooSmall { number: 9 }))));
    assert!(matches!(forwarded(10), Ok(11)));
    assert_eq!(default_user(9), 7);
    assert_eq!(default_user(12), 12);
}
#[test]
fn lexical_handlers_and_nested_options() {
    assert_eq!(catch_both(12), 14);
    assert_eq!(catch_both(99), 101);
    assert_eq!(catch_both(9), 10);
    assert!(matches!(catch_one(150), Ok(150)));
    assert!(matches!(catch_one(9), Err(TooSmall { number: 9 })));
    assert_eq!(catch_local(99), 100);
    assert_eq!(catch_local(101), 101);
    assert_eq!(try_block(100), Some(101));
    assert_eq!(try_block(101), None);
    assert_eq!(catch_loop(100), (10..50).sum());
    assert_eq!(mixed_default(9), 7);
    assert_eq!(mixed_default(10), 8);
    assert_eq!(mixed_default(11), 11);
    assert_eq!(nested_option(9), None);
    assert_eq!(nested_option(10), Some(8));
    assert_eq!(nested_option(11), Some(11));
    assert_eq!(structural_default(&MaybeNumber::Empty), 6);
    assert_eq!(structural_default(&MaybeNumber::Present { value: 11 }), 11);
    let text = Some("saved".to_owned());
    assert_eq!(clone_option(&text), "saved");
    assert_eq!(text.as_deref(), Some("saved"));
    assert_eq!(clone_option(&None), "fallback");
    let mut values = vec![10, 20, 30];
    assert_eq!(remove_or_return(&mut values, 1), 20);
    assert_eq!(remove_or_return(&mut values, 8), 70);
    assert_eq!(values, [10, 30]);
}
RS
} > "$out/probe.rs"
"$rustc" --edition 2024 --test --extern "heme_rt=$rt" "${lib_paths[@]}" "$out/probe.rs" -o "$out/probe"
"$out/probe"

# Loss of either checked operation or route must not authorize the borrow.
for mutation in missing_call duplicate_call missing_route; do
  jq --arg m "$mutation" '
    def call: .caller == "failure_default_probe.default_to_call" and .phase == "checked" and .kind == "call" and .callee == "std.num.parse_u64";
    def route: .origin.caller == "failure_default_probe.default_to_call" and .origin.phase == "checked" and .kind == "fallible";
    if $m == "missing_call" then .expressions |= map(select(call | not))
    elif $m == "duplicate_call" then .expressions |= (. + map(select(call)))
    else .fallible_terms |= map(select(route | not)) end
  ' "$out/facts.json" > "$out/$mutation.json"
  if "$native" "$ws/$file" "$out/syntax.json" "$out/$mutation.json" "$out/$mutation.rs" \
      failure_default_probe.default_to_call > "$out/$mutation.stdout" 2> "$out/$mutation.stderr"; then
    echo "unexpectedly accepted $mutation" >&2
    exit 1
  fi
  test ! -e "$out/$mutation.rs"
  test -s "$out/$mutation.stderr"
  echo "refused $mutation"
done

# A closed pass-on row is not valid if its payload temp is changed.
jq '(.fallible_terms[] | select(.origin.caller == "failure_default_probe.forwarded"
  and .origin.phase == "checked" and .kind == "raise") | .raised.value_temp) += 1' \
  "$out/facts.json" > "$out/wrong_pass_on.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/wrong_pass_on.json" "$out/wrong_pass_on.rs" \
    failure_default_probe.forwarded > "$out/wrong_pass_on.stdout" 2> "$out/wrong_pass_on.stderr"; then
  echo 'unexpectedly accepted wrong_pass_on' >&2
  exit 1
fi
test ! -e "$out/wrong_pass_on.rs"
test -s "$out/wrong_pass_on.stderr"
echo 'refused wrong_pass_on'

# A handled explicit fail is evidence-backed even when no Raise survives.
jq '.expressions |= map(select((.caller == "failure_default_probe.catch_local" and
  .phase == "checked" and .kind == "fill" and .args[0].ty == "failure_default_probe.TooBig") | not))' \
  "$out/facts.json" > "$out/missing_caught_fill.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/missing_caught_fill.json" "$out/missing_caught_fill.rs" \
    failure_default_probe.catch_local > "$out/missing_caught_fill.stdout" 2> "$out/missing_caught_fill.stderr"; then
  echo 'unexpectedly accepted missing_caught_fill' >&2
  exit 1
fi
test ! -e "$out/missing_caught_fill.rs"
test -s "$out/missing_caught_fill.stderr"
echo 'refused missing_caught_fill'

# A materialized Result.ok receiver still consumes its source value.
jq '(.expressions[] | select(.caller == "failure_default_probe.nested_option"
  and .phase == "checked" and .kind == "read" and (.ty | startswith("std.Result<"))) | .args[0].release) = "read"' \
  "$out/facts.json" > "$out/wrong_receiver_release.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/wrong_receiver_release.json" "$out/wrong_receiver_release.rs" \
    failure_default_probe.nested_option > "$out/wrong_receiver_release.stdout" 2> "$out/wrong_receiver_release.stderr"; then
  echo 'unexpectedly accepted wrong_receiver_release' >&2
  exit 1
fi
test ! -e "$out/wrong_receiver_release.rs"
test -s "$out/wrong_receiver_release.stderr"
echo 'refused wrong_receiver_release'
