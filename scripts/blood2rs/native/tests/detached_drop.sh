#!/usr/bin/env bash
# Run under heavy against unmodified compiler reports for a real whole drop.
set -euo pipefail
if [[ $# != 7 ]]; then
    echo 'usage: detached_drop.sh CONVERTER SOURCE SYNTAX FACTS SCRATCH_PARENT OWNER ROOT' >&2
    exit 2
fi
converter=$1 source=$2 syntax=$3 facts=$4 owner=$6 root=$7
scratch=$(mktemp -d "$5/detached-drop.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

# Require a real solver-materialized variant leaf with no direct drop, and
# a checked whole drop at a strict ancestor. Do not invent either record.
jq -ce --arg owner "$owner" '
    (.place_graphs[] | select(.caller==$owner and .phase=="checked" and .facts_complete)) as $graph |
    (.place_graphs[] | select(.caller==$owner and .phase=="typed")) as $typed |
    (.checked_bodies[] | select(.caller==$owner)) as $checked |
    [ $graph.places[] | . as $leaf |
      select(.up==null and .id>=$typed.place_count and any(.steps[]; .kind=="variant_field")) |
      select(all($checked.drops[]; .place!=$leaf.id)) |
      $checked.drops[] as $drop | select($drop.place<$typed.place_count) |
      $typed.places[$drop.place] as $aggregate | ($aggregate.steps|length) as $depth |
      select($leaf.root_kind==$aggregate.root_kind and $leaf.root_id==$aggregate.root_id and
             $leaf.steps[:$depth]==$aggregate.steps and $leaf.steps[$depth].kind=="variant_field") |
      $drop
    ] | unique | if length==1 then .[0] else error("expected a unique real whole drop") end
' "$facts" > "$scratch/cover.json"
"$converter" "$source" "$syntax" "$facts" "$scratch/positive.rs" "$root"
rustc --crate-type lib --edition 2024 "$scratch/positive.rs" -o "$scratch/libpositive.rlib"

jq --arg owner "$owner" --slurpfile cover "$scratch/cover.json" '
    ((.checked_bodies[],.bodies[]) | select(.caller==$owner) | .drops) |= map(select(.!=$cover[0]))
' "$facts" > "$scratch/no-cover.json"
jq --arg owner "$owner" --slurpfile cover "$scratch/cover.json" '
    (.checked_bodies[] | select(.caller==$owner) | .drops) += [$cover[0]]
' "$facts" > "$scratch/duplicate-drop.json"
jq --arg owner "$owner" '
    .access_body_kinds += [.access_body_kinds[] | select(.caller==$owner)]
' "$facts" > "$scratch/duplicate-access.json"
jq --arg owner "$owner" '
    (.access_body_kinds[] | select(.caller==$owner) | .id_lo) |= (if .==0 then 1 else 0 end)
' "$facts" > "$scratch/wrong-access.json"
for case in no-cover duplicate-drop duplicate-access wrong-access; do
    rc=0
    "$converter" "$source" "$syntax" "$scratch/$case.json" "$scratch/$case.rs" "$root" 2> "$scratch/$case.stderr" || rc=$?
    [[ $rc == 2 && ! -e $scratch/$case.rs ]]
    grep -E 'ownership facts refused: detached variant projection has no direct checked drop|facts schema/source identity mismatch' "$scratch/$case.stderr"
    printf 'refused %s without writing Rust\n' "$case"
done
