# Resolve the inner bounds before any attempt to detach its baked storage.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out ]]
grep -Fq 'index 3 out of bounds for len 3' ref.err
! grep -Fq 'heap_budget_exceeded' ref.err
