if (( ref_rc != 83 || rs_rc != 83 )); then
    echo "expected consuming indirect recursive-enum call to return 83, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
native_trap=0
rust_trap=0
bir_step ./reference trap > native-trap.out 2> native-trap.err || native_trap=$?
bir_step ./rust/program trap > rust-trap.out 2> rust-trap.err || rust_trap=$?
if (( native_trap != 101 || rust_trap != 101 )); then
    echo "expected the later view bounds trap to exit 101, got Blood $native_trap, Rust $rust_trap" >&2
    return 1
fi
test ! -s native-trap.out
diff -u native-trap.out rust-trap.out
printf '%s\n' 'blood trap: bounds_check in probe:probe.call_with_view at src/probe.blood:28: index 3 out of bounds for len 3' > wanted-trap.err
diff -u wanted-trap.err native-trap.err
diff -u wanted-trap.err rust-trap.err
