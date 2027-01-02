#!/usr/bin/env bash
# Compare the producer's actual typed/checked graphs on a long, cross-file
# type dependency chain; the source does not spell the selected type.
set -euo pipefail
[[ $# == 4 ]] || { echo 'usage: deep_type_facts.sh PINNED_FACTS EXTENDED_FACTS PINNED_SOURCE NEW_SCRATCH' >&2; exit 2; }
pinned_facts=$1 extended_facts=$2 pinned=$3 work=$4
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
mkdir "$work"
work=$(cd "$work" && pwd)
ws=$work/workspace
mkdir -p "$ws/app"
cp -R "$pinned/std" "$ws/std"
git -C "$ws" init -q
printf '%s\n' 'Workspace { toolchain: "0.0.28", members: ["app", "std"] }' > "$ws/workspace.blood"
printf '%s\n' 'Package { name: "app", version: "0.1.0" }' > "$ws/app/package.blood"
for i in 0 1 2 3 4 5; do
    printf 'namespace deep_slots\n\npub struct Layer%s { pub next: Layer%s }\n' "$i" "$((i+1))" > "$ws/app/layer$i.blood"
done
printf '%s\n' 'namespace deep_slots' '' 'pub struct Layer6 { pub items: Vec<Marker> }' 'pub struct Marker { pub id: u64 }' > "$ws/app/layer6.blood"
printf '%s\n' 'namespace deep_slots' '' 'pub fn empty(mut root: Layer0) { let _ = std.mem.take(mut root.next.next.next.next.next.next.items) }' > "$ws/app/probe.blood"
for variant in pinned extended; do
    reader=$pinned_facts
    if [[ $variant == extended ]]; then reader=$extended_facts; fi
    "$heavy" "$reader" "$ws" "$work/$variant-db" --batch app/probe.blood > "$work/$variant.jsonl"
    jq -es '[.[] | select(.kind=="facts") | .report.expressions[] | select(.callee=="std.mem.take") | {phase,ty,type_args}] | sort_by(.phase)' "$work/$variant.jsonl" > "$work/$variant.calls.json"
done
jq -e '(map(.phase)==["checked","typed"]) and all(.[]; .ty==null and .type_args==[null])' "$work/pinned.calls.json"
jq -e '(map(.phase)==["checked","typed"]) and all(.[]; .ty=="std.Vec<deep_slots.Marker>" and .type_args==[.ty])' "$work/extended.calls.json"
