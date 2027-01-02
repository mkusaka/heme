# Both inner restore paths must leave the outer arena and original owner live.
if [ "$ref_rc" -ne 136 ] || [ "$rs_rc" -ne 136 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'nested recursive arena: expected status 136 with empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
