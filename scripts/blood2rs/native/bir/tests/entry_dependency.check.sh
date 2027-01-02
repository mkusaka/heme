# Sourced by tests.sh after verifying the expected conversion refusal.
"$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage fragment > inventory.log 2>&1 || { tail -80 inventory.log; return 1; }
jq -e '(.entry_linked_ready | not) and .entry_body_blockers == [] and
    .entry_wrapper_refusal == null and
    (.entry_dependency_blocker.path | length) == 3 and
    (.entry_dependency_blocker.path[0] | contains("probe_probe.main")) and
    (.entry_dependency_blocker.path[1] | contains("probe_probe.forward")) and
    (.entry_dependency_blocker.path[2] | contains("probe_probe.grow")) and
    (.entry_dependency_blocker.blocker.example | contains("src/probe.blood:6:5 (probe_probe.grow): BIR StrPush requires its counted instruction position"))' coverage/coverage.json
if grep -Eq '^pub\(crate\) fn f_[0-9]+_probe_probe_(main|forward|grow)\(' coverage/fragment.rs.unit_*.rs; then
    echo 'refused dependency or caller appeared in the fragment' >&2
    return 1
fi
[[ -s coverage/libblood_fragment.rlib ]]
