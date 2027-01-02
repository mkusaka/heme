if ! test "$rs_rc" = 86; then
    printf "Expected overlapping buffer copies to return 86, got %s\n" "$rs_rc" >&2
    exit 1
fi
