# The acyclic switches retain checked Rust literal patterns and exit directly to their targets.
frame_shape narrow 0
frame_shape signed 0
frame_shape unsigned 0
# The entry is a larger acyclic frame with six early exits as well as its final return.
frame_shape main 0
grep -Eq -- "^[[:space:]]+-128i8 => break 'bb[0-9]+,\$" rust/*.rs
grep -Eq -- "^[[:space:]]+-9223372036854775808i64 => break 'bb[0-9]+,\$" rust/*.rs
grep -Eq -- "^[[:space:]]+18446744073709551615u64 => break 'bb[0-9]+,\$" rust/*.rs
if [[ $rs_rc != 37 ]]; then
    printf 'integer switch exit status: expected 37, got %s\n' "$rs_rc" >&2
    exit 1
fi
