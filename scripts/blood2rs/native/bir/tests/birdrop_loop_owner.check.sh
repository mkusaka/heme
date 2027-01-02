# Both loop exits must preserve the pair after an owning replacement and continue.
if [ "$ref_rc" -ne 137 ] || [ "$rs_rc" -ne 137 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'owning loop: expected status 137 with empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
