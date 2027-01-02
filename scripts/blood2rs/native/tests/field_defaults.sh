#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: field_defaults.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
converter=$1 facts=$2 syntax=$3 pinned=$4 scratch=$5
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws=$scratch/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
rel=app/field_defaults_probe.blood
cp "$here/field_defaults_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$scratch/test-db" app)
"$heavy" "$facts" "$ws" "$scratch/db" --batch "$rel" > "$scratch/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$scratch/raw.jsonl" > "$scratch/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$scratch/syntax.json"
roots=(defaults_probe.record defaults_probe.message defaults_probe.literal_defaults defaults_probe.tagged defaults_probe.panel defaults_probe.view defaults_probe.entries defaults_probe.header)
"$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/facts.json" "$scratch/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-name defaults_probe --crate-type=lib "$scratch/generated.rs" -o "$scratch/libdefaults_probe.rlib"
cat > "$scratch/verify.rs" <<'EOF'
use defaults_probe::{Record, Message, Level, Tagged, record, message, literal_defaults, tagged, panel, Style, view, entries, header};
fn main() {
    assert!(matches!(record(), Record { number: 41 }));
    assert!(matches!(message(), Message::Data { label, enabled: true, size: 3 } if label == "data"));
    let defaults = literal_defaults();
    assert_eq!(defaults.fraction.to_bits(), 1.25f32.to_bits());
    assert_eq!(defaults.label, "gamma");
    assert_eq!(defaults.repeated, [0.5; 3]);
    assert!(matches!(tagged(), Tagged::Data { level: Level::High }));
    assert!(matches!(panel().style, Style::Named { title, level: Level::High } if title == "menu"));
    let options = view().options;
    assert_eq!(options.size, 8);
    assert!(matches!(options.style, Style::Named { title, level: Level::Low } if title == "main"));
    assert_eq!(entries().views[0].options.size, 8);
    assert!(matches!(header().style, Style::Sized { title, size: 12 } if title == "header"));
}
EOF
"$heavy" rustc --edition=2024 --extern "defaults_probe=$scratch/libdefaults_probe.rlib" "$scratch/verify.rs" -o "$scratch/verify"
"$scratch/verify"
refuse() {
    local case=$1 edit=$2 reason=$3
    jq -c "$edit" "$scratch/facts.json" > "$scratch/$case.json"
    if "$converter" "$ws/$rel" "$scratch/syntax.json" "$scratch/$case.json" "$scratch/$case.rs" "${roots[@]}" 2> "$scratch/$case.stderr"; then
        echo "accepted contradictory defaults: $case" >&2; exit 1
    fi
    grep "$reason" "$scratch/$case.stderr"
    test ! -e "$scratch/$case.rs"
}
refuse bad_id '(.contracts[] | select(.caller=="defaults_probe.Record") | .values[0].id) = 1' 'facts schema/source identity mismatch'
refuse cyclic_value '(.contracts[] | select(.caller=="defaults_probe.Record") | .values[-1].children[0]) = 3' 'facts schema/source identity mismatch'
refuse wrong_target '(.contracts[] | select(.caller=="defaults_probe.Record") | .values[-1].path.hops[0].id_lo) += 1' 'field default requires'
refuse wrong_value '(.contracts[] | select(.caller=="defaults_probe.Record") | .values[0].bits) += 1' 'field default requires'
refuse wrong_enum_value '(.contracts[] | select(.caller=="defaults_probe.Message") | .values[1].bool_value) = false' 'enum field default lacks'
refuse wrong_repeat '(.contracts[] | select(.caller=="defaults_probe.LiteralDefaults") | .values[] | select(.kind=="repeat") | .number) += 1' 'field default requires'
refuse wrong_float '(.expressions[] | select(.caller=="defaults_probe.FRACTION" and .kind=="literal") | .literal_bits) += 1' 'field default requires'
refuse wrong_text '(.expressions[] | select(.caller=="defaults_probe.LABEL" and .kind=="text") | .literal_text) = "contradictory"' 'field default requires'
refuse wrong_tag '(.contracts[] | select(.caller=="defaults_probe.Tagged") | .values[] | select(.kind=="make_enum") | .number) = 0' 'enum field default lacks'
refuse wrong_payload_order '(.contracts[] | select(.caller=="defaults_probe.Panel") | .values[] | select(.kind=="make_enum" and (.children | length)==2) | .children) |= reverse' 'field default requires'
refuse unexpected_omission '(.contracts[] | select(.caller=="defaults_probe.Panel") | .values[] | select(.kind=="make_enum" and (.children | length)==2) | .used_default) = true' 'field default requires'
refuse copied_omission_conflict '(.contracts[] | select(.caller=="defaults_probe.View") | .values[] | select(.kind=="int" or .kind=="typed") | .bits) += 1' 'field default requires'
refuse nested_list_variant_conflict '(.contracts[] | select(.caller=="defaults_probe.Entries") | .values[] | select(.kind=="make_enum" and (.children | length)==0) | .number) = 0' 'field default requires'
refuse wrong_variant_omission '(.contracts[] | select(.caller=="defaults_probe.Header") | .values[] | select(.kind=="int" or .kind=="typed") | .bits) += 1' 'field default requires'
