#!/usr/bin/env bash
set -euo pipefail
[[ $# == 5 ]] || { echo 'usage: integer_enum_repr.sh CONVERTER FACTS SYNTAX PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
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
rel=app/integer_enum_repr_probe.blood
cp "$here/integer_enum_repr_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$work/raw.jsonl" > "$work/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$work/syntax.json"
roots=(integer_enum_repr_probe.Channel integer_enum_repr_probe.State)
"$converter" "$ws/$rel" "$work/syntax.json" "$work/facts.json" "$work/generated.rs" "${roots[@]}"
"$heavy" rustc --edition=2024 --crate-type=lib --crate-name generated "$work/generated.rs" -o "$work/libgenerated.rlib"
cat > "$work/check.rs" <<'EOF'
use generated::{Channel, State};
use std::mem::{align_of, size_of};
fn main() {
    assert_eq!(size_of::<Channel>(), size_of::<u8>());
    assert_eq!(align_of::<Channel>(), align_of::<u8>());
    assert_eq!(size_of::<State>(), size_of::<u32>());
    assert_eq!(align_of::<State>(), align_of::<u32>());
    assert!(Channel::Red != Channel::Green);
    assert_eq!([Channel::Red as u8, Channel::Green as u8, Channel::Blue as u8], [0, 1, 2]);
    assert_eq!([State::Idle as u32, State::Running as u32], [0, 1]);
}
EOF
"$heavy" rustc --edition=2024 --extern "generated=$work/libgenerated.rlib" "$work/check.rs" -o "$work/check"
"$work/check"
refuse() {
    local label=$1 edit=$2 reason=$3
    jq -c "$edit" "$work/facts.json" > "$work/$label.json"
    if "$converter" "$ws/$rel" "$work/syntax.json" "$work/$label.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory integer enum proof: $label" >&2; exit 1
    fi
    grep "$reason" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse wrong_width '(.contracts[] | select(.caller=="integer_enum_repr_probe.Channel") | .repr_tag) = "u16"' 'enum representation disagrees'
refuse overridden_alignment '(.contracts[] | select(.caller=="integer_enum_repr_probe.Channel") | .align) = 8' 'enum representation disagrees'
refuse wrong_order '(.contracts[] | select(.caller=="integer_enum_repr_probe.Channel") | .variants) |= reverse' 'enum variant disagrees'
