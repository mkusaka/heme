"$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage fragment > inventory.log 2>&1 || { tail -80 inventory.log; return 1; }
jq -e '.entry_linked_ready and .linked_ready > 0 and .entry_body_blockers == [] and
    all(.blockers[]; (.only > 0) == (.only_example != null))' coverage/coverage.json
[[ -s coverage/libblood_fragment.rlib ]]
