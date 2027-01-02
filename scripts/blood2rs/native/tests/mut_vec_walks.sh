#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: mut_vec_walks.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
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
rel=app/mut_vec_walk_probe.blood
cp "$here/mut_vec_walk_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" std/vec.blood > "$work/raw.jsonl"
for f in "$rel" std/vec.blood; do
    name=$(basename "$f")
    jq -ce --arg f "$f" 'select(.kind=="facts" and .report.source_file==$f).report' "$work/raw.jsonl" > "$work/$name.facts.json"
    "$heavy" "$syntax" "$ws/$f" "$f" > "$work/$name.surface.json"
done
make_manifest() {
    ruby -rjson -rdigest -e '
      ws, work, facts, syntax, local_facts, rel = ARGV
      sha = ->(f) { Digest::SHA256.file(f).hexdigest }
      map = Dir.chdir(ws) { Dir.glob("**/{*.blood,package.lock}").sort.to_h { |f| [f,sha.call(f)] } }
      files = [rel,"std/vec.blood"].map do |f|
        name = File.basename(f)
        sem = f == rel ? local_facts : work + "/" + name + ".facts.json"
        syn = work + "/" + name + ".surface.json"
        {relative:f,source:ws+"/"+f,facts:sem,syntax:syn,facts_sha256:sha.call(sem),syntax_sha256:sha.call(syn)}
      end
      puts JSON.generate(version:1,workspace_root:ws,workspace_sha256:Digest::SHA256.hexdigest(JSON.generate(map)),exporter_sha256:sha.call(facts),semantic_exporter_sha256:sha.call(facts),syntax_exporter_sha256:sha.call(syntax),files:files)
    ' "$ws" "$work" "$facts" "$syntax" "$1" "$rel" > "$2"
}
input=$work/mut_vec_walk_probe.blood.facts.json
roots=(mut_vec_walk_probe.repair mut_vec_walk_probe.replace)
make_manifest "$input" "$work/manifest.json"
"$converter" --audit "$work/manifest.json" "$work/audit.json" "${roots[@]}"
"$converter" --manifest "$work/manifest.json" "$work/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generated "$work/generated.rs" -o "$work/libgenerated.rlib"
cat > "$work/check.rs" <<'EOF'
fn main() {
    use generated::{Cell, Grid, repair, replace};
    let mut grid = Grid { cells: vec![Cell { a: 1, b: 2 }; 3], version: 4 };
    repair(&mut grid, 23);
    assert!(grid.cells.iter().all(|x| (x.a, x.b) == (23, 17)));
    assert_eq!(grid.version, 23);
    let mut values = vec![19; 3];
    replace(&mut values, 31);
    assert_eq!(values, [31; 3]);
    let mut empty = Vec::new();
    replace(&mut empty, 31);
    assert!(empty.is_empty());
}
EOF
"$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/check.rs" -o "$work/check"
"$work/check"
refuse() {
    local label=$1 edit=$2
    jq -c "$edit" "$input" > "$work/$label.facts.json"
    make_manifest "$work/$label.facts.json" "$work/$label.manifest.json"
    if "$converter" --manifest "$work/$label.manifest.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory mutable walk facts: $label" >&2
        exit 1
    fi
    grep -E "mut_vec_walk_probe.repair:$rel:[0-9]+-[0-9]+: mutable iterator needs a checked whole-Vec loan" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse missing_lender '(.checked_bodies[] | select(.caller=="mut_vec_walk_probe.repair") | .loans) |= map(select(.holder == null))'
refuse missing_splice 'del(.expressions[] | select(.caller=="mut_vec_walk_probe.repair" and .phase=="checked" and .kind=="splice_mut"))'
refuse wrong_length '(.expressions[] | select(.caller=="mut_vec_walk_probe.repair" and .kind=="intrinsic" and .intrinsic=="buf_slice_mut") | .args[2].temp) = 0'
refuse wrong_write '[.place_graphs[] | select(.caller=="mut_vec_walk_probe.repair" and .phase=="checked") | .places[] | select(.steps[0].kind=="element" and .steps[1].kind=="field") | .id][0] as $id | (.expressions[] | select(.caller=="mut_vec_walk_probe.repair" and .phase=="checked" and .kind=="fill" and .target_place==$id) | .target_place) = 0'
