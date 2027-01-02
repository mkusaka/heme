# One buffer and two cells exceed the inherited limit of two allocations.
if [ "$ref_rc" -ne 101 ] || [ "$rs_rc" -ne 101 ] ||
    ! grep -Fxq 'blood trap: heap_budget_exceeded in <std.rt> (expr 0)' ref.err; then
    printf 'recursive buffer clone: expected the shared allocation-budget trap, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
