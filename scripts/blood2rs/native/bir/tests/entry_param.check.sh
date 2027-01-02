# A callable body may be emitted even when the executable ABI refuses it.
"$here/inventory.sh" "$bir" "$PWD/bir-db" '' coverage fragment > inventory.log 2>&1 || { tail -80 inventory.log; return 1; }
refusal=$(jq -er 'select((.entry_linked_ready | not) and .entry_body_blockers == [] and
    .entry_dependency_blocker == null) | .entry_wrapper_refusal | strings' coverage/coverage.json) || return 1
grep -F -- "$refusal" rust.log
grep -Eq '^pub\(crate\) fn f_[0-9]+_probe_probe_main\(' coverage/fragment.rs.unit_*.rs
[[ -s coverage/libblood_fragment.rlib ]]
