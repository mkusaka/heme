# The now-supported dependency chain must agree with the executable audit.
"$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage > inventory.log 2>&1 || { tail -80 inventory.log; return 1; }
jq -e '.entry_linked_ready and .entry_body_blockers == [] and
    .entry_dependency_blocker == null and .native_root_blocker == null and .entry_wrapper_refusal == null' coverage/coverage.json || return 1
local body_name
for body_name in main forward grow; do
    grep -Eq "^pub\\(crate\\) fn f_[0-9]+_probe_probe_${body_name}\\(" rust/main.rs.unit_*.rs || {
        printf 'Missing emitted body for probe.%s\n' "$body_name" >&2
        return 1
    }
done
