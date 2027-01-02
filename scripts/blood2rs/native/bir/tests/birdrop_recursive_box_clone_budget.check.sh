# Three fresh Box cells must use exactly the declared three-allocation budget.
if [ "$ref_rc" -ne 110 ] || [ "$rs_rc" -ne 110 ]; then
    printf 'recursive Box clone: expected Blood/Rust 110, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
