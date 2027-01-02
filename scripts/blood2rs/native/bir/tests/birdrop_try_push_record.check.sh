if [ "$ref_rc" -ne 140 ] || [ "$rs_rc" -ne 140 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'try-push with cloned record: expected status 140 and empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
