# Static literal retention is a no-op, but the callable must still run.
if [[ $rs_rc != 38 ]]; then
    printf 'Expected static literal indirect call to exit 38, got %s\n' "$rs_rc" >&2
    return 1
fi
