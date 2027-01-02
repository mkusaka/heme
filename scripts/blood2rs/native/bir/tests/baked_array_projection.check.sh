# Run the same two executables with a dynamic index one past the baked array.
[[ $ref_rc == 89 && $rs_rc == 89 && ! -s ref.out && ! -s ref.err ]] || return 1
baked_ref_rc=0
baked_rs_rc=0
bir_step ./reference past-end > baked-ref.out 2> baked-ref.err || baked_ref_rc=$?
bir_step ./rust/program past-end > baked-rust.out 2> baked-rust.err || baked_rs_rc=$?
[[ $baked_ref_rc == 101 && $baked_rs_rc == 101 && ! -s baked-ref.out ]] || return 1
cmp baked-ref.out baked-rust.out || return 1
cmp baked-ref.err baked-rust.err || return 1
grep -Fx 'blood trap: bounds_check in probe:probe.lookup at src/probe.blood:23: index 256 out of bounds for len 256' baked-rust.err || return 1
