# The primary diagnostic blames the trapping expression, not a machine frame.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out && ! -s rs.out ]] || return 1
cmp ref.err <(printf '%s\n' 'blood trap: bounds_check in probe:probe.inline_leaf at src/probe.blood:6: index 2 out of bounds for len 2')
