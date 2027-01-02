if (( ref_rc != 68 || rs_rc != 68 )); then
    echo "expected successful indirect call to return 68, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
native_trap=0
rust_trap=0
bir_step ./reference trap > native-trap.out 2> native-trap.err || native_trap=$?
bir_step ./rust/program trap > rust-trap.out 2> rust-trap.err || rust_trap=$?
if (( native_trap != 101 || rust_trap != 101 )); then
    echo "expected both indirect bounds traps to exit 101, got Blood $native_trap, Rust $rust_trap" >&2
    return 1
fi
test ! -s native-trap.out
diff -u native-trap.out rust-trap.out
# Both indices are out of bounds; native checks the writable place first.
printf '%s\n' 'blood trap: bounds_check in probe:probe.call_with_view at src/probe.blood:13: index 2 out of bounds for len 2' > wanted-trap.err
diff -u wanted-trap.err native-trap.err
diff -u native-trap.err rust-trap.err
