# The last queued child must charge the same inherited deadline as the root.
if [ "$ref_rc" -ne 101 ] || [ "$rs_rc" -ne 101 ] ||
    ! grep -Fxq 'blood trap: heap_budget_exceeded in <std.rt> (expr 0)' ref.err; then
    printf 'recursive Box clone: expected the shared allocation-budget trap, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
