if [[ $rs_rc != 30 ]]; then
    printf 'Expected the complete text copy to return 30, got %s\n' "$rs_rc" >&2
    exit 1
fi
