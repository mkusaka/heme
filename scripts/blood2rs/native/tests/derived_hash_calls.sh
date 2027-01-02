#!/usr/bin/env bash
set -euo pipefail
[[ $# == 6 ]] || { echo 'usage: derived_hash_calls.sh CONVERTER FACTS SYNTAX PINNED_SOURCE HEME_RT NEW_SCRATCH' >&2; exit 2; }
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
rel=app/derived_hash_call_probe.blood
cp "$here/derived_hash_call_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" std/num.blood > "$work/raw.jsonl"
for f in "$rel" std/num.blood; do
    name=$(basename "$f")
    jq -ce --arg f "$f" 'select(.kind=="facts" and .report.source_file==$f).report' "$work/raw.jsonl" > "$work/$name.facts.json"
    "$heavy" "$syntax" "$ws/$f" "$f" > "$work/$name.surface.json"
done
make_manifest() {
    ruby -rjson -rdigest -e '
      ws, work, facts, syntax, local_facts, rel = ARGV
      sha = ->(f) { Digest::SHA256.file(f).hexdigest }
      map = Dir.chdir(ws) { Dir.glob("**/{*.blood,package.lock}").sort.to_h { |f| [f,sha.call(f)] } }
      files = [rel,"std/num.blood"].map do |f|
        name = File.basename(f)
        sem = f == rel ? local_facts : work + "/" + name + ".facts.json"
        syn = work + "/" + name + ".surface.json"
        {relative:f,source:ws+"/"+f,facts:sem,syntax:syn,facts_sha256:sha.call(sem),syntax_sha256:sha.call(syn)}
      end
      puts JSON.generate(version:1,workspace_root:ws,workspace_sha256:Digest::SHA256.hexdigest(JSON.generate(map)),exporter_sha256:sha.call(facts),semantic_exporter_sha256:sha.call(facts),syntax_exporter_sha256:sha.call(syntax),files:files)
    ' "$ws" "$work" "$facts" "$syntax" "$1" "$rel" > "$2"
}
input=$work/derived_hash_call_probe.blood.facts.json
roots=(derived_hash_call_probe.hash_temp derived_hash_call_probe.hash_input)
make_manifest "$input" "$work/manifest.json"
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
mkdir "$work/project"
printf '[package]\nname = "derived-hash-call"\nversion = "0.1.0"\nedition = "2024"\n[lib]\npath = "../generated.rs"\n[[bin]]\nname = "check-hash"\npath = "check.rs"\n[dependencies]\nheme-rt = { path = "%s" }\n' "$runtime" > "$work/project/Cargo.toml"
cat > "$work/project/check.rs" <<'EOF'
fn main() {
    use derived_hash_call::{Point, hash_input, hash_temp};
    let expected = 587822039052767831;
    assert_eq!(hash_temp(7, 11), expected);
    assert_eq!(hash_input(Point { x: 7, y: 11 }), expected);
}
EOF
"$heavy" cargo run --offline --manifest-path "$work/project/Cargo.toml" --bin check-hash
refuse() {
    local label=$1 edit=$2
    jq -c "$edit" "$input" > "$work/$label.facts.json"
    make_manifest "$work/$label.facts.json" "$work/$label.manifest.json"
    if "$converter" --manifest "$work/$label.manifest.json" "$work/$label.rs" derived_hash_call_probe.hash_temp 2> "$work/$label.stderr"; then
        echo "accepted contradictory derived Hash facts: $label" >&2
        exit 1
    fi
    grep -E "derived_hash_call_probe.hash_temp:$rel:[0-9]+-[0-9]+: Hash call needs the exact checked derived impl and argument route" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse missing_checked_witness 'del(.evidence_graphs[] | select(.caller=="derived_hash_call_probe.hash_temp" and .phase=="checked"))'
refuse wrong_impl_id '(.evidence_graphs[] | select(.caller=="derived_hash_call_probe.hash_temp") | .rows[0].path.hops[0].id_lo) += 1'
refuse missing_impl_access 'del(.access_body_kinds[] | select(.caller=="derived_hash_call_probe.Hash_for_Point"))'
refuse wrong_argument_temp '(.expressions[] | select(.caller=="derived_hash_call_probe.hash_temp" and .callee=="std.Hash.hash") | .args[0].temp) = 0'
