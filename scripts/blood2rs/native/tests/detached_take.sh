#!/usr/bin/env bash
# Run through heavy against unmodified compiler reports for a real whole take.
set -euo pipefail
if [[ $# != 7 ]]; then
    echo 'usage: detached_take.sh CONVERTER SOURCE SYNTAX FACTS SCRATCH_PARENT OWNER ROOT' >&2
    exit 2
fi
converter=$1 source=$2 syntax=$3 facts=$4 owner=$6 root=$7
scratch=$(mktemp -d "$5/detached-take.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
jq -ce --arg owner "$owner" '
    (.place_graphs[]|select(.caller==$owner and .phase=="checked" and .facts_complete)) as $g |
    (.place_graphs[]|select(.caller==$owner and .phase=="typed")) as $t |
    (.checked_bodies[]|select(.caller==$owner)) as $o |
    [ $g.places[] as $leaf |
      select($leaf.id>=$t.place_count and $leaf.up==null and all($o.drops[]; .place!=$leaf.id)) |
      $g.uses[] as $use | select($use.place<$t.place_count and $use.release=="take") |
      $t.places[$use.place] as $ancestor | ($ancestor.steps|length) as $n |
      select($leaf.root_kind==$ancestor.root_kind and $leaf.root_id==$ancestor.root_id and
             $leaf.steps[:$n]==$ancestor.steps and $leaf.steps[$n].kind=="variant_field") |
      $use.consumer_op
    ] | unique | if length>0 then . else error("expected a real covering take") end
' "$facts" > "$scratch/ops.json"
"$converter" "$source" "$syntax" "$facts" "$scratch/positive.rs" "$root"
rustc --crate-type lib --edition 2024 "$scratch/positive.rs" -o "$scratch/libpositive.rlib"

jq --arg w "$owner" --slurpfile ops "$scratch/ops.json" '
    (.place_graphs[] | select(.caller==$w and .phase=="checked") | .uses[]) |=
      (.consumer_op as $op | if $ops[0]|index($op) then .release="copy" else . end)
' "$facts" > "$scratch/copied.json"
jq --arg w "$owner" --slurpfile ops "$scratch/ops.json" '
    .expressions |= map(.op as $op | select(.caller!=$w or .phase!="checked" or .kind!="read" or ($ops[0]|index($op)|not)))
' "$facts" > "$scratch/missing-read.json"
jq --arg w "$owner" --slurpfile ops "$scratch/ops.json" '
    (.place_graphs[] | select(.caller==$w and .phase=="typed") | .transfers) |=
      map(.op as $op | select($ops[0]|index($op)|not))
' "$facts" > "$scratch/missing-typed-transfer.json"
for case in copied missing-read missing-typed-transfer; do
    rc=0
    "$converter" "$source" "$syntax" "$scratch/$case.json" "$scratch/$case.rs" "$root" 2> "$scratch/$case.stderr" || rc=$?
    [[ $rc == 2 && ! -e $scratch/$case.rs ]]
    grep -E 'ownership facts refused: detached variant projection has no direct checked drop|facts schema/source identity mismatch' "$scratch/$case.stderr"
    printf 'refused %s without writing Rust\n' "$case"
done
