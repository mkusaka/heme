# The owned failure payload survives its callee's cleanup; the outer deadline is then restored.
test "$rs_rc" = 73
# Catching must not reset the already exhausted outer allowance while still in its scope.
native_trap=0
rust_trap=0
bir_step ./reference again > budget.ref.out 2> budget.ref.err || native_trap=$?
bir_step ./rust/program again > budget.rs.out 2> budget.rs.err || rust_trap=$?
test "$native_trap" = 101
test "$rust_trap" = 101
diff -u budget.ref.out budget.rs.out
diff -u budget.ref.err budget.rs.err
grep -Fq 'heap_budget_exceeded in probe:probe.first at src/probe.blood:7' budget.rs.err
