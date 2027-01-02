if ! test "$rs_rc" = 116; then
    printf "Expected all owned append paths to return 116, got %s\n" "$rs_rc" >&2
    exit 1
fi
