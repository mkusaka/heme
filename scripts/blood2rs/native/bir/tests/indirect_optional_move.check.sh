# Sourced after the native and Rust observations have been compared.
if [[ $rs_rc != 143 ]]; then
    printf 'Expected the indirect Move and surviving sibling read to exit 143, got %s\n' "$rs_rc" >&2
    return 1
fi
