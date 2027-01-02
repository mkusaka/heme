#!/usr/bin/env bash
# Real compiler evidence for shaped propagation and an existing Result in a handler.
set -euo pipefail
if (( $# != 6 )); then
  echo 'usage: failure_results.sh BLOOD_FACTS BLOOD_SYNTAX NATIVE PINNED_STD RUSTC NEW_OUT' >&2
  exit 2
fi
facts=$(realpath "$1"); syntax=$(realpath "$2"); native=$(realpath "$3")
std=$(realpath "$4"); rustc=$(realpath "$5")
mkdir "$6"; out=$(realpath "$6"); ws=$out/ws
mkdir -p "$ws/app"
cp -R "$std" "$ws/std"
file=app/result_probe.blood
cp "$(dirname "$0")/failure_result_probe.blood" "$ws/$file"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
"$syntax" "$ws/$file" "$file" > "$out/syntax.json"
"$facts" "$ws" "$out/db" "$file" > "$out/facts.json"
"$native" "$ws/$file" "$out/syntax.json" "$out/facts.json" "$out/converted.rs" \
  result_probe.result_raise result_probe.result_handle result_probe.option_or_fail \
  result_probe.nominal_early result_probe.nominal_error
{
  cat "$out/converted.rs"
  cat <<'RS'
#[test]
fn existing_results_and_nominal_shapes() {
    assert!(matches!(result_raise(Ok(11)), Ok(12)));
    assert!(matches!(result_raise(Err(Limit { n: 11 })), Err(Limit { n: 11 })));
    assert_eq!(result_handle(Ok(11)), 12);
    assert_eq!(result_handle(Err(Limit { n: 11 })), 13);
    assert!(matches!(option_or_fail(None), Ok(None)));
    assert!(matches!(option_or_fail(Some(100)), Ok(Some(100))));
    assert!(matches!(option_or_fail(Some(101)), Err(Limit { n: 101 })));
    assert!(matches!(nominal_early(MaybeNumber::Empty), MaybeNumber::Empty));
    assert!(matches!(nominal_early(MaybeNumber::Present { value: 12 }), MaybeNumber::Present { value: 13 }));
    assert!(matches!(nominal_error(Outcome::Accepted { value: 12 }), Outcome::Accepted { value: 13 }));
    assert!(matches!(nominal_error(Outcome::Rejected { error: Limit { n: 12 } }), Outcome::Rejected { error: Limit { n: 12 } }));
}
RS
} > "$out/probe.rs"
"$rustc" --edition 2024 --test "$out/probe.rs" -o "$out/probe"
"$out/probe"

jq '.expressions |= map(select((.caller == "result_probe.result_handle" and .phase == "checked" and
  .kind == "bind" and .args[0].ty == "result_probe.Limit") | not))' \
  "$out/facts.json" > "$out/missing_error_bind.json"
if "$native" "$ws/$file" "$out/syntax.json" "$out/missing_error_bind.json" "$out/missing_error_bind.rs" \
    result_probe.result_handle > "$out/missing_error_bind.stdout" 2> "$out/missing_error_bind.stderr"; then
  echo 'unexpectedly accepted missing_error_bind' >&2
  exit 1
fi
test ! -e "$out/missing_error_bind.rs"
test -s "$out/missing_error_bind.stderr"
echo 'refused missing_error_bind'
