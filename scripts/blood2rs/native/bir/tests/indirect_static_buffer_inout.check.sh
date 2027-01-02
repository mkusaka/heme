# The first call detaches the constant, the second reuses the detached copy.
[[ $ref_rc == 94 && $rs_rc == 94 && ! -s ref.out && ! -s ref.err && ! -s rs.out && ! -s rs.err ]] || return 1
limit=$(command -v timeout || command -v gtimeout) || return 1
native_bounds=0
rust_bounds=0
bir_step "$limit" -k 5s 30s ./reference bounds > bounds.ref.out 2> bounds.ref.err || native_bounds=$?
bir_step "$limit" -k 5s 30s ./rust/program bounds > bounds.rust.out 2> bounds.rust.err || rust_bounds=$?
expected='blood trap: bounds_check in probe:probe.invoke at src/probe.blood:13: index 2 out of bounds for len 2'
[[ $native_bounds == 101 && $rust_bounds == 101 && ! -s bounds.ref.out && ! -s bounds.rust.out ]] || return 1
cmp -s bounds.ref.err <(printf '%s\n' "$expected") || return 1
cmp bounds.ref.err bounds.rust.err
