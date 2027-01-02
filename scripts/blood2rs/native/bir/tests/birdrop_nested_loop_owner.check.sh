# An owning cleanup inside the nested loop must leave the outer owner intact.
if [ "$ref_rc" -ne 141 ] || [ "$rs_rc" -ne 141 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'nested owning loop: expected status 141 with empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
