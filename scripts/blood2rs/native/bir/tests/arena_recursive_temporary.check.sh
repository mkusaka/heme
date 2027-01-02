# Both copies must remain readable after the original temporary is dropped.
if [ "$ref_rc" -ne 138 ] || [ "$rs_rc" -ne 138 ] || [ -s ref.out ] || [ -s rs.out ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'recursive arena temporary: expected status 138 with empty streams, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
