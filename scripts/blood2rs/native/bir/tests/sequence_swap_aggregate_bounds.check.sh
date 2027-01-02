[[ $rs_rc == 101 && ! -s rs.out && $(wc -l < rs.err) -eq 1 ]] || return 1
grep -Fxq 'blood trap: bounds_check in probe:probe.swap_rows at src/probe.blood:7: index 2 out of bounds for len 2' rs.err || return 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_swap_rows[(]/ { body=1; seen++ }
    /^}/ { body=0 }
    body && /blood_bounds/ { checks++ }
    body && /[.]swap_bytes[(]/ { swaps++; if (checks < 2) bad=1 }
    END { exit !(seen == 1 && swaps == 1 && !bad) }
' rust/*.rs
