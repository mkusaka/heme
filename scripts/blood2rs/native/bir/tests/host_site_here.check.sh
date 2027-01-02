test "$rs_rc" -eq 54 || return 1
grep -E '(^|/)src/probe\.blood:4: 20$' rs.err || return 1
grep -E '(^|/)src/probe\.blood:5: 34$' rs.err || return 1
test "$(wc -l < rs.err)" -eq 2
