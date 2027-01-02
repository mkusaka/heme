test "$rs_rc" = 101 || { printf "Expected a bounds trap, got %s\n" "$rs_rc" >&2; exit 1; }
grep -Fx "blood trap: bounds_check in probe:probe.copy_past_len at src/probe.blood:5" rs.err || exit 1
