#!/bin/bash
# Real Blood 0.0.28 reader coverage. All tools run under the caller's build slot.
set -euo pipefail
syntax=${1:?blood-syntax executable}
facts=${2:?blood-facts executable}
b2r=${3:?native converter executable}
scratch=${4:?new scratch directory}
mkdir "$scratch"
scratch=$(cd "$scratch" && pwd)
ws="$scratch/workspace"
mkdir "$ws"
git -C "$ws" init -q
printf '%s\n' 'Package { name: "ffi-layout-fixture" }' > "$ws/package.blood"
cat > "$ws/layout.blood" <<'EOF'
namespace layout_fixture

@repr(C, nopad) @derive(Copy)
pub struct Pair { first: u64, second: i64 }

@repr(C)
pub struct Padded { tag: u8, payload: u64 }

@repr(C) @derive(Copy)
pub struct Matrix { tag: u8, words: [[u16; 3]; 2], tail: u32 }

pub fn fixture_identity(value: u64) -> u64 { value }
EOF
"$syntax" "$ws/layout.blood" layout.blood > "$scratch/syntax.json"
"$facts" "$ws" "$scratch/db" --batch layout.blood > "$scratch/raw.jsonl"
jq -ce '.report | select(.source_file=="layout.blood")' "$scratch/raw.jsonl" > "$scratch/facts.json"
sha() { shasum -a 256 "$1" | awk '{print $1}'; }
workspace_sha=$(printf '{"layout.blood":"%s","package.blood":"%s"}' "$(sha "$ws/layout.blood")" "$(sha "$ws/package.blood")" | shasum -a 256 | awk '{print $1}')
jq -n --arg ws "$ws" --arg wd "$workspace_sha" --arg sd "$(sha "$syntax")" --arg fd "$(sha "$facts")" \
  --arg syntax "$scratch/syntax.json" --arg facts "$scratch/facts.json" \
  --arg sh "$(sha "$scratch/syntax.json")" --arg fh "$(sha "$scratch/facts.json")" \
  '{version:1,workspace_root:$ws,workspace_sha256:$wd,exporter_sha256:$fd,semantic_exporter_sha256:$fd,syntax_exporter_sha256:$sd,files:[{relative:"layout.blood",source:($ws+"/layout.blood"),syntax:$syntax,facts:$facts,syntax_sha256:$sh,facts_sha256:$fh}]}' > "$scratch/manifest.json"
"$b2r" --audit "$scratch/manifest.json" "$scratch/audit.json" layout_fixture.Pair layout_fixture.Padded layout_fixture.Matrix
"$b2r" --manifest "$scratch/manifest.json" "$scratch/generated.rs" layout_fixture.Pair layout_fixture.Padded layout_fixture.Matrix
rustc --edition=2024 --crate-type=lib "$scratch/generated.rs" -o "$scratch/liblayout.rlib"
cat > "$scratch/reference.c" <<'EOF'
#include <stddef.h>
#include <stdint.h>
struct Pair { uint64_t first; int64_t second; };
struct Padded { uint8_t tag; uint64_t payload; };
struct Matrix { uint8_t tag; uint16_t words[2][3]; uint32_t tail; };
_Static_assert(sizeof(struct Pair) == 16 && _Alignof(struct Pair) == 8, "Pair layout");
_Static_assert(offsetof(struct Pair, first) == 0 && offsetof(struct Pair, second) == 8, "Pair offsets");
_Static_assert(sizeof(struct Padded) == 16 && _Alignof(struct Padded) == 8, "Padded layout");
_Static_assert(offsetof(struct Padded, tag) == 0 && offsetof(struct Padded, payload) == 8, "Padded offsets");
_Static_assert(sizeof(struct Matrix) == 20 && _Alignof(struct Matrix) == 4, "Matrix layout");
_Static_assert(offsetof(struct Matrix, tag) == 0 && offsetof(struct Matrix, words) == 2 && offsetof(struct Matrix, tail) == 16, "Matrix offsets");
EOF
clang -std=c11 -Wall -Wextra -Werror -c "$scratch/reference.c" -o "$scratch/reference.o"

refuse() {
    local case=$1 filter=$2 root=${3:-layout_fixture.Pair}
    jq -ce "$filter" "$scratch/facts.json" > "$scratch/$case.json"
    if "$b2r" "$ws/layout.blood" "$scratch/syntax.json" "$scratch/$case.json" "$scratch/$case.rs" "$root" > "$scratch/$case.stdout" 2> "$scratch/$case.stderr"; then
        echo "accepted contradictory compiler layout evidence: $case" >&2; exit 1
    fi
    test ! -e "$scratch/$case.rs"
    grep -Eq 'layout.blood:[0-9]+-[0-9]+: repr\(C\) struct' "$scratch/$case.stderr"
}
refuse missing '.contracts |= map(select(.caller != "layout_fixture.Pair"))'
refuse wrong_nopad '(.contracts[] | select(.caller == "layout_fixture.Pair").nopad) = false'
refuse wrong_field '(.contracts[] | select(.caller == "layout_fixture.Pair").fields[1].ty.spell) = "u64"'
refuse wrong_field_id '(.contracts[] | select(.caller == "layout_fixture.Pair").fields[1].ty.id) = 999999'
refuse wrong_in_range_id '(.contracts[] | select(.caller == "layout_fixture.Pair").fields[1].ty.id) = 0'
refuse wrong_align '(.contracts[] | select(.caller == "layout_fixture.Pair").fields[1].align) = 8'
refuse wrong_ownership '(.contracts[] | select(.caller == "layout_fixture.Pair").ownership) = "affine"'
refuse wrong_array_shape '(.contracts[] | select(.caller == "layout_fixture.Matrix").fields[1].ty.spell) = "[[u16; 2]; 3]"' layout_fixture.Matrix
refuse wrong_array_id '(.contracts[] | select(.caller == "layout_fixture.Matrix").fields[1].ty.id) = 0' layout_fixture.Matrix
jq -ce '(.declarations[] | select(.canonical=="layout_fixture.Pair") | .derives) = []' "$scratch/syntax.json" > "$scratch/omitted-derive.syntax.json"
jq -ce '(.contracts[] | select(.caller=="layout_fixture.Pair") | .ownership) = "affine"' "$scratch/facts.json" > "$scratch/omitted-derive.facts.json"
if "$b2r" "$ws/layout.blood" "$scratch/omitted-derive.syntax.json" "$scratch/omitted-derive.facts.json" "$scratch/omitted-derive.rs" layout_fixture.Pair 2> "$scratch/omitted-derive.stderr"; then
    echo 'accepted a C record with a physically written but unprojected derive' >&2
    exit 1
fi
test ! -e "$scratch/omitted-derive.rs"
grep -Eq 'layout.blood:[0-9]+-[0-9]+: repr\(C\) struct' "$scratch/omitted-derive.stderr"
printf '%s\n' 'verified real C record layouts with scalars and arrays, and ten layout refusals'
