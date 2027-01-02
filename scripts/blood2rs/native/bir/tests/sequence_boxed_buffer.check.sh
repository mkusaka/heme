if ! test "$rs_rc" = 76; then
    printf "Expected the boxed-buffer ownership transitions to return 76, got %s\n" "$rs_rc" >&2
    exit 1
fi
