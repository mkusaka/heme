if ! test "$rs_rc" = 90; then
    printf "Expected recursive buffer resize to return 90, got %s\n" "$rs_rc" >&2
    exit 1
fi
