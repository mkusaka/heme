# A real std allocator exhausts the caller's budget. Check quiet diagnostics
# independently of the paired comparison; physical backtraces are not covered.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out && ! -s rs.out ]] || return 1
printf '%s\n' 'blood trap: heap_budget_exceeded in probe:probe.limited at src/probe.blood:5' > expected.err
cmp -s expected.err ref.err && cmp -s expected.err rs.err || return 1
