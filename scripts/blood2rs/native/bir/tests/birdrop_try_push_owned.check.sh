if [ "$ref_rc" -ne 139 ] || [ "$rs_rc" -ne 139 ] || [ -s ref.err ] || [ -s rs.err ]; then
    printf 'owning try-push: expected status 139 and empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
