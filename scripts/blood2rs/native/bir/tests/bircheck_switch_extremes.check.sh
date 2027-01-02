# Require checked BIR switches to exercise real Rust literal patterns.
grep -Eq -- '^[[:space:]]+-128i8 => [0-9]+,$' rust/*.rs
grep -Eq -- '^[[:space:]]+-9223372036854775808i64 => [0-9]+,$' rust/*.rs
grep -Eq -- '^[[:space:]]+18446744073709551615u64 => [0-9]+,$' rust/*.rs
[[ $rs_rc == 37 ]]
