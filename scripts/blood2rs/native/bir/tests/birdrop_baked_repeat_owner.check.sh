if [ "$ref_rc" -ne 153 ] || [ "$rs_rc" -ne 153 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'repeated baked owners: expected status 153 and empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
