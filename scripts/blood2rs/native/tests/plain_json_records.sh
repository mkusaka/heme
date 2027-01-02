#!/usr/bin/env bash
set -euo pipefail
[[ $# == 6 ]] || { echo 'usage: plain_json_records.sh CONVERTER FACTS SYNTAX PINNED_SOURCE HEME_RT NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 runtime=$5 work=$6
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
rel=app/plain_json_record_probe.blood
cp "$here/plain_json_record_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" std/json.blood > "$work/raw.jsonl"
for f in "$rel" std/json.blood; do
    name=$(basename "$f")
    jq -ce --arg f "$f" 'select(.kind=="facts" and .report.source_file==$f).report' "$work/raw.jsonl" > "$work/$name.facts.json"
    "$heavy" "$syntax" "$ws/$f" "$f" > "$work/$name.surface.json"
done
make_manifest() {
    ruby -rjson -rdigest -e '
      ws, work, facts, syntax, local_facts, rel = ARGV
      sha = ->(f) { Digest::SHA256.file(f).hexdigest }
      map = Dir.chdir(ws) { Dir.glob("**/{*.blood,package.lock}").sort.to_h { |f| [f,sha.call(f)] } }
      files = [rel,"std/json.blood"].map do |f|
        name=File.basename(f)
        sem=f==rel ? local_facts : work+"/"+name+".facts.json"
        syn=work+"/"+name+".surface.json"
        {relative:f,source:ws+"/"+f,facts:sem,syntax:syn,facts_sha256:sha.call(sem),syntax_sha256:sha.call(syn)}
      end
      puts JSON.generate(version:1,workspace_root:ws,workspace_sha256:Digest::SHA256.hexdigest(JSON.generate(map)),exporter_sha256:sha.call(facts),semantic_exporter_sha256:sha.call(facts),syntax_exporter_sha256:sha.call(syntax),files:files)
    ' "$ws" "$work" "$facts" "$syntax" "$1" "$rel" > "$2"
}
input=$work/plain_json_record_probe.blood.facts.json
roots=(plain_json_record_probe.Entry plain_json_record_probe.Label plain_json_record_probe.AllOptional plain_json_record_probe.Limits plain_json_record_probe.OmitFields plain_json_record_probe.OmitAll)
make_manifest "$input" "$work/manifest.json"
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
mkdir "$work/project"
printf '[package]\nname = "plain-json-record"\nversion = "0.1.0"\nedition = "2024"\n[lib]\npath = "../generated.rs"\n[[bin]]\nname = "check-json"\npath = "check.rs"\n[dependencies]\nheme-rt = { path = "%s" }\n' "$runtime" > "$work/project/Cargo.toml"
cat > "$work/project/check.rs" <<'EOF'
use heme_rt::{Json, json::{Token, decode, encode}};
use plain_json_record::{AllOptional, Entry, Label, Limits, OmitAll, OmitFields};

fn main() {
    let a = decode::<Entry>(r#"{"title":"one","serial":7}"#).ok().unwrap();
    assert_eq!((a.enabled, a.title.as_str(), a.serial, a.note.as_str()), (true, "one", 7, "seed"));
    assert_eq!(&*encode(&a), r#"{"enabled":true,"title":"one","serial":7,"note":"seed"}"#);
    let b = decode::<Entry>(r#"{"note":"extra","serial":3,"unknown":[[0]],"titl\u0065":"two","enabled":false}"#).ok().unwrap();
    assert_eq!((b.enabled, b.title.as_str(), b.serial, b.note.as_str()), (false, "two", 3, "extra"));
    let mut at = 2;
    let label = Label::from_json(b"xx {\"text\":\"ok\"}tail", &mut at).ok().unwrap();
    assert_eq!((label.text.as_str(), at), ("ok", 16));
    let mut short = [0u8; 5];
    let mut written = 2;
    label.to_json(&mut short, &mut written);
    assert_eq!((written, short), (15, [0, 0, b'{', b'"', b't']));
    let mut at = 2;
    let deep = Label::from_json_at(b"xx {\"text\":\"ok\"}tail", &mut at, heme_rt::json::MAX_DEPTH).err().unwrap();
    assert_eq!((at, deep.at, deep.found), (2, 3, Token::Open));
    let optional = decode::<AllOptional>("{}").ok().unwrap();
    assert_eq!((optional.flag, optional.label.as_str()), (true, "default"));
    let opt_text = decode::<AllOptional>(r#"{"label":"present"}"#).ok().unwrap();
    assert_eq!((opt_text.flag, opt_text.label.as_str()), (true, "present"));
    let wire = r#"{"count":4294967295,"port":65535,"low":-128,"high":32767}"#;
    let limits = decode::<Limits>(wire).ok().unwrap();
    assert_eq!((limits.count, limits.port, limits.low, limits.high), (u32::MAX, u16::MAX, i8::MIN, i16::MAX));
    assert_eq!(&*encode(&limits), wire);
    let outside = decode::<Limits>(r#"{"count":4294967296}"#).err().unwrap();
    assert_eq!((outside.at, &*outside.expected, outside.found), (9, "u32", Token::Number));
    assert_eq!(outside.field.as_deref(), Some("count"));
    let omitted = OmitFields { lead: String::new(), note: String::new(), key: "k".into(), tail: String::new(), keep: String::new() };
    assert_eq!(&*encode(&omitted), r#"{"key":"k","keep":""}"#);
    let present = OmitFields { lead: "a".into(), note: String::new(), key: "k".into(), tail: "z".into(), keep: String::new() };
    assert_eq!(&*encode(&present), r#"{"lead":"a","key":"k","tail":"z","keep":""}"#);
    let from = decode::<OmitFields>(r#"{"key":"k","tail":"z"}"#).ok().unwrap();
    assert_eq!((from.lead.as_str(), from.note.as_str(), from.tail.as_str(), from.keep.as_str()), ("", "seed", "z", ""));
    assert_eq!(&*encode(&from), r#"{"note":"seed","key":"k","tail":"z","keep":""}"#);
    let empty = decode::<OmitAll>("{}").ok().unwrap();
    assert!(empty.text.is_empty());
    assert_eq!(&*encode(&empty), "{}");
    let mut short_omit = [0; 4];
    let mut at_omit = 2;
    omitted.to_json(&mut short_omit, &mut at_omit);
    assert_eq!((at_omit, short_omit), (23, [0, 0, b'{', b'"']));
    let absent = Label::absent().ok().unwrap();
    assert!(absent.text.is_empty());
    let absent_entry = Entry::absent().ok().unwrap();
    assert_eq!((absent_entry.enabled, absent_entry.title.as_str(), absent_entry.serial, absent_entry.note.as_str()), (true, "", 0, "seed"));
    let err = decode::<Entry>(r#"{"title":"a"}"#).err().unwrap();
    assert_eq!((err.at, &*err.expected, err.found), (0, "u64", Token::Missing));
    assert_eq!(err.field.as_deref(), Some("serial"));
    let dup = decode::<Label>(r#"{"text":"a","text":"b"}"#).err().unwrap();
    assert_eq!((dup.at, &*dup.expected, dup.found), (12, "a unique field", Token::Str));
    assert_eq!(dup.field.as_deref(), Some("text"));
}
EOF
"$heavy" cargo run --offline --manifest-path "$work/project/Cargo.toml" --bin check-json
refuse() {
    local label=$1 edit=$2 reason=${3:-Json record requires all four matching typed and Access-solved derive methods} root=${4:-Entry}
    jq -c "$edit" "$input" > "$work/$label.facts.json"
    make_manifest "$work/$label.facts.json" "$work/$label.manifest.json"
    if "$converter" --manifest "$work/$label.manifest.json" "$work/$label.rs" "plain_json_record_probe.$root" 2> "$work/$label.stderr"; then
        echo "accepted contradictory Json derive facts: $label" >&2
        exit 1
    fi
    grep -E "plain_json_record_probe.$root:$rel:[0-9]+-[0-9]+: $reason" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse missing_method 'del(.derived_methods[] | select(.caller=="plain_json_record_probe.Json_for_Entry" and .member==2 and .phase=="checked"))'
refuse incomplete '(.derived_methods[] | select(.caller=="plain_json_record_probe.Json_for_Entry" and .member==2 and .phase=="checked") | .facts_complete) = false'
refuse wrong_target '(.derived_methods[] | select(.caller=="plain_json_record_probe.Json_for_Entry") | .target_lo) += 1'
refuse duplicate_method '.derived_methods += [.derived_methods[] | select(.caller=="plain_json_record_probe.Json_for_Entry" and .member==0 and .phase=="checked")]'
refuse wrong_cursor '(.derived_methods[] | select(.caller=="plain_json_record_probe.Json_for_Entry" and .member==2) | .params[1].mode) = "view"'
refuse wrong_default '(.contracts[] | select(.caller=="plain_json_record_probe.Entry") | .values[] | select(.kind=="bool") | .bool_value) = false' 'Json record requires one to five exact standard scalar fields'
refuse missing_narrow_impl 'del(.references[] | select(.caller=="plain_json_record_probe.Json_for_Limits" and .name=="std.Json_for_u32" and .provenance=="typed_slot"))' 'Json record requires one to five exact standard scalar fields' Limits
policy_reason='private variant/custom field attributes require explicit lowering'
refuse missing_policy 'del(.contracts[] | select(.caller=="plain_json_record_probe.OmitFields") | .fields[0].bool_attribute)' "$policy_reason" OmitFields
refuse wrong_policy '(.contracts[] | select(.caller=="plain_json_record_probe.OmitFields") | .fields[0].bool_attribute.value) = false' "$policy_reason" OmitFields
refuse wrong_policy_owner '(.contracts[] | select(.caller=="plain_json_record_probe.OmitFields") | .fields[0].bool_attribute.owner.hops[0].id_lo) += 1' "$policy_reason" OmitFields
refuse wrong_policy_digest '(.contracts[] | select(.caller=="plain_json_record_probe.OmitFields") | .fields[0].bool_attribute.digest) = ("0" * 64)' "$policy_reason" OmitFields
if "$converter" --manifest "$work/manifest.json" "$work/renamed.rs" plain_json_record_probe.Renamed 2> "$work/renamed.stderr"; then
    echo 'accepted an unsupported Json field policy' >&2
    exit 1
fi
grep -E "plain_json_record_probe.Renamed:$rel:[0-9]+-[0-9]+:.*(field attribute|wire-policy)" "$work/renamed.stderr"
test ! -e "$work/renamed.rs"
