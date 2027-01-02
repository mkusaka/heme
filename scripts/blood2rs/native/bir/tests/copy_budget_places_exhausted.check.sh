# With no copies left, the first store must trap at its own allocation site.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out ]] || return 1
grep -Fxq 'blood trap: buffer_copy_budget_exceeded in probe:probe.update at src/probe.blood:8' ref.err
