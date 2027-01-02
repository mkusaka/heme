# A caught heap-owning buffer can be detached after leaving a zero-copy scope.
test "$rs_rc" = 79
# The same detachment is still counted when it is executed inside the scope.
native_trap=0
rust_trap=0
bir_step ./reference grow > budget.ref.out 2> budget.ref.err || native_trap=$?
bir_step ./rust/program grow > budget.rs.out 2> budget.rs.err || rust_trap=$?
test "$native_trap" = 101
test "$rust_trap" = 101
diff -u budget.ref.out budget.rs.out
diff -u budget.ref.err budget.rs.err
grep -Fq 'buffer_copy_budget_exceeded' budget.rs.err
