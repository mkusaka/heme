# The caller allocates successfully after catching the budgeted function's failure.
test "$rs_rc" = 61
# The same callee must still reject a real allocation inside its zero-heap scope.
native_trap=0
rust_trap=0
bir_step ./reference grow > budget.ref.out 2> budget.ref.err || native_trap=$?
bir_step ./rust/program grow > budget.rs.out 2> budget.rs.err || rust_trap=$?
test "$native_trap" = 101
test "$rust_trap" = 101
diff -u budget.ref.out budget.rs.out
diff -u budget.ref.err budget.rs.err
grep -Fq 'heap_budget_exceeded in probe:probe.first at src/probe.blood:8' budget.rs.err
