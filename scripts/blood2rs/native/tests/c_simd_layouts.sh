#!/usr/bin/env bash
set -euo pipefail
[[ $# == 6 ]] || { echo 'usage: c_simd_layouts.sh CONVERTER FACTS SYNTAX PINNED_SOURCE HEME_RT NEW_SCRATCH' >&2; exit 2; }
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
rel=app/c_simd_layout_probe.blood
cp "$here/c_simd_layout_probe.blood" "$ws/$rel"
(cd "$ws" && "$heavy" blood test --offline --db "$work/test-db" app)
"$heavy" "$facts" "$ws" "$work/facts-db" --batch "$rel" > "$work/raw.jsonl"
jq -ce 'select(.kind=="facts").report' "$work/raw.jsonl" > "$work/facts.json"
"$heavy" "$syntax" "$ws/$rel" "$rel" > "$work/surface.json"
roots=(c_simd_layout_probe.VectorRecord c_simd_layout_probe.SmallVectorRecord)
"$converter" "$ws/$rel" "$work/surface.json" "$work/facts.json" "$work/generated.rs" "${roots[@]}"
mkdir "$work/project"
printf '[package]\nname = "vector-layout-probe"\nversion = "0.1.0"\nedition = "2024"\n[lib]\npath = "../generated.rs"\n[dependencies]\nheme-rt = { path = "%s" }\n' "$runtime" > "$work/project/Cargo.toml"
"$heavy" cargo build --offline --manifest-path "$work/project/Cargo.toml"
cat > "$work/layout.c" <<'EOF'
#include <stddef.h>
#include <stdint.h>
typedef float F32x2 __attribute__((ext_vector_type(2)));
typedef _Float16 F16x4 __attribute__((ext_vector_type(4)));
typedef uint32_t U32x4 __attribute__((ext_vector_type(4)));
typedef uint8_t U8x2 __attribute__((ext_vector_type(2)));
struct VectorRecord { uint8_t tag; F32x2 samples[2]; F16x4 ink; U32x4 lanes; };
struct SmallVectorRecord { U8x2 lanes; uint16_t tail; };
_Static_assert(offsetof(struct VectorRecord, samples) == 8, "sample offset");
_Static_assert(offsetof(struct VectorRecord, ink) == 24, "ink offset");
_Static_assert(offsetof(struct VectorRecord, lanes) == 32, "lane offset");
_Static_assert(sizeof(struct VectorRecord) == 48 && _Alignof(struct VectorRecord) == 16, "record layout");
_Static_assert(offsetof(struct SmallVectorRecord, tail) == 2, "tail offset");
_Static_assert(sizeof(struct SmallVectorRecord) == 4 && _Alignof(struct SmallVectorRecord) == 2, "small record layout");
EOF
"$heavy" clang -std=c11 -Wall -Wextra -Werror -fsyntax-only "$work/layout.c"
refuse() {
    local label=$1 edit=$2
    jq -c "$edit" "$work/facts.json" > "$work/$label.json"
    if "$converter" "$ws/$rel" "$work/surface.json" "$work/$label.json" "$work/$label.rs" "${roots[@]}" 2> "$work/$label.stderr"; then
        echo "accepted contradictory vector storage facts: $label" >&2
        exit 1
    fi
    grep -E "c_simd_layout_probe.VectorRecord:$rel:[0-9]+-[0-9]+: repr\(C\) struct needs matching scalar, array or vector storage layout" "$work/$label.stderr"
    test ! -e "$work/$label.rs"
}
refuse missing_layout 'del(.contracts[] | select(.caller=="c_simd_layout_probe.VectorRecord") | .abi_layout)'
refuse wrong_offset '(.contracts[] | select(.caller=="c_simd_layout_probe.VectorRecord") | .abi_layout.offsets[1]) += 1'
refuse wrong_alignment '(.contracts[] | select(.caller=="c_simd_layout_probe.VectorRecord") | .abi_layout.align) = 8'
refuse wrong_holes '(.contracts[] | select(.caller=="c_simd_layout_probe.VectorRecord") | .abi_layout.holes) = 0'
refuse wrong_lane '(.contracts[] | select(.caller=="c_simd_layout_probe.VectorRecord") | .fields[2].ty.spell) = "simd<u16, 4>"'
jq -c '(.types[] | select(.kind=="simd" and .name=="f16") | .size) = 2' "$work/surface.json" > "$work/wrong_surface.json"
if "$converter" "$ws/$rel" "$work/wrong_surface.json" "$work/facts.json" "$work/wrong_surface.rs" "${roots[@]}" 2> "$work/wrong_surface.stderr"; then
    echo 'accepted a Surface width that disagrees with the physical field type' >&2
    exit 1
fi
grep -E "c_simd_layout_probe.VectorRecord:$rel:[0-9]+-[0-9]+: repr\(C\) struct has unsupported or unprojected attributes or field types" "$work/wrong_surface.stderr"
test ! -e "$work/wrong_surface.rs"
