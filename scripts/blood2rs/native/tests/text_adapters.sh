#!/usr/bin/env bash
# Replay actual batch reader evidence for text_adapters.blood. Only the negative
# controls modify reports. Run this suite under the shared heavy wrapper.
set -euo pipefail
if (( $# != 5 )); then
  echo 'usage: text_adapters.sh NATIVE BLOOD_FACTS_OR_SHA256 FIXTURE_WORKSPACE BATCH_JSONL NEW_OUT' >&2
  exit 2
fi
native=$(realpath "$1"); reader=$2; work=$(realpath "$3"); batch=$(realpath "$4")
mkdir "$5"
out=$(realpath "$5")
repo=$(cd "$(dirname "$0")/../../../.." && pwd)
file=app/fixture.blood
cmp "$work/$file" "$(dirname "$0")/text_adapters.blood"
sha() { shasum -a 256 "$@" | cut -d ' ' -f 1; }
[[ $reader =~ ^[0-9a-f]{64}$ ]] || reader=$(sha "$(realpath "$reader")")
jq -e -c --arg file "$file" 'select(.kind == "facts" and .report.source_file == $file) | .report' "$batch" > "$out/facts.json"
jq -e -c --arg file "$file" 'select(.kind == "syntax" and .report.file == $file) | .report' "$batch" > "$out/syntax.json"
# The manifest hashes the exact sorted, compact object of source-file digests.
workspace_sha=$(
  cd "$work"
  find . \( -name .git -o -name .blood -o -name __pycache__ \) -prune -o \( -name '*.blood' -o -name package.lock \) -exec shasum -a 256 {} + |
    while read -r digest file; do printf '%s\t%s\n' "${file#./}" "$digest"; done |
    jq -RncSj '[inputs | split("\t") | {key: .[0], value: .[1]}] | from_entries' | sha
)
manifest() {
  local facts=$1 dest=$2
  jq -n --arg file "$file" --arg work "$work" --arg sha "$workspace_sha" --arg reader "$reader" \
    --arg syntax "$out/syntax.json" --arg ssha "$(sha "$out/syntax.json")" \
    --arg facts "$facts" --arg fsha "$(sha "$facts")" \
    '{version: 1, workspace_root: $work, workspace_sha256: $sha, exporter_sha256: $reader,
      files: [{relative: $file, source: ($work + "/" + $file), syntax: $syntax,
        syntax_sha256: $ssha, facts: $facts, facts_sha256: $fsha}]}' > "$dest"
}
roots=(text_adapters.split_owned text_adapters.join_owned text_adapters.uppercase
  text_adapters.replace_owned text_adapters.lines_owned text_adapters.splitn_owned text_adapters.words_owned
  text_adapters.utf8_bytes text_adapters.empty_bytes text_adapters.zero_bytes text_adapters.bytes_empty
  text_adapters.valid_bytes text_adapters.ascii_bytes text_adapters.equals_bytes text_adapters.prefix_bytes text_adapters.suffix_bytes
  text_adapters.signed_default text_adapters.signed_bytes_default text_adapters.radix_default
  text_adapters.small_unsigned_default text_adapters.float_default text_adapters.bool_default
  text_adapters.nested_vec text_adapters.reserved_vec text_adapters.shrink_words text_adapters.clear_words
  text_adapters.swap_words text_adapters.reverse_numbers text_adapters.vec_size
  text_adapters.empty_map text_adapters.reserve_map text_adapters.insert_map text_adapters.insert_view_map text_adapters.put_map
  text_adapters.has_map text_adapters.has_bytes_map text_adapters.remove_map text_adapters.size_map text_adapters.clear_map)
manifest "$out/facts.json" "$out/manifest.json"
"$native" --audit "$out/manifest.json" "$out/audit.json" "${roots[@]}"
jq -e '.emission_ok and (.emitted | length == 39) and (.diagnostics == []) and (.runtime_crates == ["heme-rt"])' "$out/audit.json"
"$native" --manifest "$out/manifest.json" "$out/converted.rs" "${roots[@]}"

mkdir "$out/src"
printf '[package]\nname = "blood2rs-text-test"\nversion = "0.0.0"\nedition = "2024"\n[dependencies]\nheme-rt = { path = "%s/crates/heme-rt" }\n' "$repo" > "$out/Cargo.toml"
# Preserve the emitter's crate-level attributes and all declarations verbatim.
cp "$out/converted.rs" "$out/src/lib.rs"
tee -a "$out/src/lib.rs" > /dev/null <<'RS'
#[test]
fn split_keeps_empty_fields() {
    for (s, sep, expected) in [
        ("é◇◇β◇", "◇", &vec!["é", "", "β", ""][..]),
        ("ababa", "aba", &vec!["", "ba"]),
        ("◇", "◇", &vec!["", ""]),
        ("", "◇", &vec![""]),
        ("", "", &vec![""]),
        ("é◇", "", &vec!["é◇"]),
    ] {
        assert_eq!(split_owned(s, sep), expected);
    }
}

#[test]
fn join_preserves_separator_and_order() {
    for (parts, sep, expected) in [
        (&["é", "", "β", ""][..], "◇", "é◇◇β◇"),
        (&[], "◇", ""),
        (&["é"], "◇", "é"),
        (&["é", "β"], "", "éβ"),
    ] {
        let parts = parts.iter().copied().map(String::from).collect();
        assert_eq!(join_owned(&parts, sep), expected);
    }
}

#[test]
fn upper_uses_simple_mappings() {
    assert_eq!(uppercase("aéß ﬃ"), "AÉß ﬃ");
    assert_eq!(uppercase(""), "");
}

#[test]
fn owned_transforms_retain_delimiters() {
    assert_eq!(replace_owned("aaa", "aa", "◇"), "◇a");
    assert_eq!(replace_owned("é◇", "", "/"), "é◇");
    assert_eq!(replace_owned("a◇a", "◇", ""), "aa");
    assert_eq!(lines_owned("\r\nb\r\r"), ["", "b\r"]);
    assert_eq!(lines_owned("a\r\n\n"), ["a", ""]);
    assert!(lines_owned("").is_empty());
    assert_eq!(splitn_owned("k=a=b", "=", 2), ["k", "a=b"]);
    assert!(splitn_owned("é◇", "", 0).is_empty());
    assert_eq!(splitn_owned("é◇", "", 3), ["é◇"]);
    assert_eq!(splitn_owned("aa◇", "◇", u64::MAX), ["aa", ""]);
    assert_eq!(words_owned("\u{b}hi\u{b}\t\u{a0}other\u{c}word"), ["\u{b}hi\u{b}", "\u{a0}other", "word"]);
}

#[test]
fn byte_views_preserve_content_and_utf8_validity() {
    assert_eq!(utf8_bytes("é\0"), [195, 169, 0]);
    assert!(bytes_empty(&empty_bytes()) && bytes_empty(&zero_bytes(0)));
    let z = zero_bytes(3);
    assert!(!bytes_empty(&z) && equals_bytes(&z, &[0, 0, 0]));
    assert!(valid_bytes(&[195, 169]) && !valid_bytes(&[237, 160, 128]));
    assert!(!valid_bytes(&[240, 159, 146]) && !valid_bytes(&[192, 175]));
    assert!(ascii_bytes(&[0, 127]) && !ascii_bytes(&[0, 128]));
    assert!(equals_bytes(&[0, 255], &[0, 255]) && !equals_bytes(&[0], &[0, 1]));
    assert!(prefix_bytes(&[0, 255], &[0]) && !prefix_bytes(&[0], &[0, 255]));
    assert!(suffix_bytes(&[0, 255], &[255]) && suffix_bytes(&[0], &[]));
}

#[test]
fn numeric_parser_failures_select_the_fallback() {
    assert_eq!(signed_default("-9223372036854775808", 7), i64::MIN);
    assert_eq!(signed_default("9223372036854775808", 7), 7);
    assert_eq!(signed_default(" 12", 7), 7);
    assert_eq!(signed_bytes_default(&[45, 49, 50], 9), -12);
    assert_eq!(signed_bytes_default(&[255], 9), 9);
    assert_eq!(radix_default("-ff", 16, 7), -255);
    assert_eq!(radix_default("z", 36, 7), 35);
    assert_eq!(radix_default("2", 2, 7), 7);
    assert_eq!(small_unsigned_default("+255", 0), 255);
    assert_eq!(small_unsigned_default("256", 17), 17);
    assert_eq!(float_default("1.25", 3.5), 1.25);
    assert_eq!(float_default("1.25_", 3.5), 3.5);
    assert!(bool_default("true", false) && !bool_default("TRUE", false) && bool_default("TRUE", true));
}

#[test]
fn generic_vectors_preserve_types_and_mutations() {
    let nested: Vec<Vec<String>> = nested_vec();
    let reserved: Vec<bool> = reserved_vec(8);
    assert!(nested.is_empty() && reserved.is_empty());
    let mut words = vec![String::from("é"), String::from("b"), String::from("c")];
    shrink_words(&mut words, u64::MAX);
    assert_eq!(vec_size(&words), (3, false));
    swap_words(&mut words, 0, 2);
    shrink_words(&mut words, 2);
    assert_eq!(words, ["c", "b"]);
    clear_words(&mut words);
    assert_eq!(vec_size(&words), (0, true));
    let mut values = vec![1, 2, 3];
    reverse_numbers(&mut values);
    assert_eq!(values, [3, 2, 1]);
}

#[test]
fn generic_maps_preserve_owned_keys_and_borrowed_probes() {
    assert!(empty_map().is_empty());
    let mut m = reserve_map(3);
    insert_map(&mut m, String::from("é"), 1);
    insert_view_map(&mut m, "a\0b", 3);
    let _ = put_map(&mut m, String::from("é"), 2);
    assert_eq!(size_map(&m), 2);
    assert!(has_map(&m, "é") && !has_map(&m, "e"));
    assert!(has_bytes_map(&m, &[97, 0, 98]) && !has_bytes_map(&m, &[255]));
    assert_eq!(remove_map(&mut m, "é"), Some(2));
    assert_eq!(size_map(&m), 1);
    assert!(!has_map(&m, "é"));
    clear_map(&mut m);
    assert_eq!(size_map(&m), 0);
}
RS
cargo test --offline --release --manifest-path "$out/Cargo.toml"

site=$(jq -c '[.expressions[] | select(.caller == "text_adapters.split_owned" and .phase == "checked" and .kind == "call") | {start, end}] | if length == 1 then .[0] else error("missing checked call") end' "$out/facts.json")
for control in wrong-definition wrong-slot missing-checked duplicate-checked wrong-release wrong-use missing-place-graph; do
  jq --arg control "$control" '
    if $control == "missing-place-graph" then
      .place_graphs |= map(select(.caller != "text_adapters.split_owned" or .phase != "checked"))
    else .expressions |= map(
      if .caller != "text_adapters.split_owned" or .phase != "checked" or .kind != "call" then .
      elif $control == "wrong-definition" then .definition = "std.text.join"
      elif $control == "wrong-slot" then .slot += 1
      elif $control == "missing-checked" then empty
      elif $control == "duplicate-checked" then .,.
      elif $control == "wrong-release" then .args[0].release = "take"
      elif $control == "wrong-use" then .args[0].use_id = .args[1].use_id
      else error("unknown control") end) end' "$out/facts.json" > "$out/$control.json"
  manifest "$out/$control.json" "$out/$control.manifest.json"
  if "$native" --audit "$out/$control.manifest.json" "$out/$control.audit.json" "${roots[0]}" 2> "$out/$control.stderr"; then
    echo "accepted negative control: $control" >&2; exit 1
  fi
  test ! -e "$out/$control.audit.json"
  range=$(jq -r '"\(.start)..\(.end)"' <<< "$site")
  grep -F "$file:$range: invalid checked call evidence for std.text.split" "$out/$control.stderr"
done

jq '.expressions |= map(if .caller == "text_adapters.utf8_bytes" and .kind == "call" and .phase == "checked" then .args[0].ty = "u64" else . end)' "$out/facts.json" > "$out/wrong-byte-source.json"
manifest "$out/wrong-byte-source.json" "$out/wrong-byte-source.manifest.json"
if "$native" --manifest "$out/wrong-byte-source.manifest.json" "$out/wrong-byte-source.rs" text_adapters.utf8_bytes 2> "$out/wrong-byte-source.stderr"; then
  echo 'accepted byte adapter with contradictory source type' >&2; exit 1
fi
test ! -e "$out/wrong-byte-source.rs"
range=$(jq -r '.expressions[] | select(.caller == "text_adapters.utf8_bytes" and .phase == "checked" and .kind == "call") | "\(.start)..\(.end)"' "$out/facts.json")
grep -F "$file:$range: invalid checked call evidence for std.bytes.of_str" "$out/wrong-byte-source.stderr"

jq '.expressions |= map(if .caller == "text_adapters.signed_default" and .kind == "call" and .phase == "checked" then .fails = ["std.Malformed"] else . end)' "$out/facts.json" > "$out/wrong-parse-failures.json"
manifest "$out/wrong-parse-failures.json" "$out/wrong-parse-failures.manifest.json"
if "$native" --manifest "$out/wrong-parse-failures.manifest.json" "$out/wrong-parse-failures.rs" text_adapters.signed_default 2> "$out/wrong-parse-failures.stderr"; then
  echo 'accepted incomplete numeric parser failure set' >&2; exit 1
fi
test ! -e "$out/wrong-parse-failures.rs"
range=$(jq -r '.expressions[] | select(.caller == "text_adapters.signed_default" and .phase == "checked" and .kind == "call") | "\(.start)..\(.end)"' "$out/facts.json")
grep -F "$file:$range: invalid checked call evidence for std.num.parse_i64" "$out/wrong-parse-failures.stderr"

jq '.expressions |= map(if .caller == "text_adapters.shrink_words" and .callee == "std.Vec.truncate" and .phase == "checked" then .type_args = ["u8"] else . end)' "$out/facts.json" > "$out/wrong-vec-specialization.json"
manifest "$out/wrong-vec-specialization.json" "$out/wrong-vec-specialization.manifest.json"
if "$native" --manifest "$out/wrong-vec-specialization.manifest.json" "$out/wrong-vec-specialization.rs" text_adapters.shrink_words 2> "$out/wrong-vec-specialization.stderr"; then
  echo 'accepted a vector specialized at a contradictory element type' >&2; exit 1
fi
test ! -e "$out/wrong-vec-specialization.rs"
range=$(jq -r '.expressions[] | select(.caller == "text_adapters.shrink_words" and .callee == "std.Vec.truncate" and .phase == "checked") | "\(.start)..\(.end)"' "$out/facts.json")
grep -F "$file:$range: invalid checked call evidence for std.Vec.truncate" "$out/wrong-vec-specialization.stderr"

jq '.expressions |= map(if .caller == "text_adapters.swap_words" and .intrinsic == "buf_swap" and .phase == "checked" then .intrinsic_total = true else . end)' "$out/facts.json" > "$out/wrong-swap-effect.json"
manifest "$out/wrong-swap-effect.json" "$out/wrong-swap-effect.manifest.json"
if "$native" --manifest "$out/wrong-swap-effect.manifest.json" "$out/wrong-swap-effect.rs" text_adapters.swap_words 2> "$out/wrong-swap-effect.stderr"; then
  echo 'accepted a contradictory vector swap trap guarantee' >&2; exit 1
fi
test ! -e "$out/wrong-swap-effect.rs"
range=$(jq -r '.expressions[] | select(.caller == "text_adapters.swap_words" and .intrinsic == "buf_swap" and .phase == "checked") | "\(.start)..\(.end)"' "$out/facts.json")
grep -F "$file:$range: invalid checked call evidence for buf_swap" "$out/wrong-swap-effect.stderr"

jq '.expressions |= map(if .caller == "text_adapters.insert_map" and .callee == "std.Map.insert" and .phase == "checked" then .args[1].release = "read" else . end)' "$out/facts.json" > "$out/wrong-map-key-move.json"
manifest "$out/wrong-map-key-move.json" "$out/wrong-map-key-move.manifest.json"
if "$native" --manifest "$out/wrong-map-key-move.manifest.json" "$out/wrong-map-key-move.rs" text_adapters.insert_map 2> "$out/wrong-map-key-move.stderr"; then
  echo 'accepted a map insertion with contradictory moved-key evidence' >&2; exit 1
fi
test ! -e "$out/wrong-map-key-move.rs"
range=$(jq -r '.expressions[] | select(.caller == "text_adapters.insert_map" and .callee == "std.Map.insert" and .phase == "checked" and .kind == "call") | "\(.start)..\(.end)"' "$out/facts.json")
grep -F "$file:$range: invalid checked call evidence for std.Map.insert" "$out/wrong-map-key-move.stderr"
