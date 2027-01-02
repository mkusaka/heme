if ! test "$rs_rc" = 84; then
    printf "Expected mutable buffer slice COW to return 84, got %s\n" "$rs_rc" >&2
    exit 1
fi
