if ! test "$rs_rc" = 92; then
    printf "Expected aligned buffer operations to return 92, got %s\n" "$rs_rc" >&2
    exit 1
fi
if ! grep -F "#[repr(align(128))] struct BIR_EMPTY_SLICE_128_Storage" rust/main.rs >/dev/null; then
    printf "Expected a dedicated 128-byte-aligned empty slice sentinel\n" >&2
    exit 1
fi
