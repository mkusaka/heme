# The normal and early-exit paths must leave distinct buffer owners behind.
if [ "$ref_rc" -ne 146 ] || [ "$rs_rc" -ne 146 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'conditional owning push: expected status 146 with empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
