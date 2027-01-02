# Both bounds checks precede detaching the first place of the baked buffer.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out ]] || return 1
grep -Fq 'index 3 out of bounds for len 3' ref.err || return 1
if grep -Fq 'heap_budget_exceeded' ref.err; then return 1; fi
