[[ $rs_rc == 112 && ! -s rs.out && ! -s rs.err ]] || return 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_swap_rows[(]/ { body=1; seen++ }
    /^}/ { body=0 }
    body && /[.]swap_bytes[(]/ { swaps++ }
    body && /blood_bounds/ { checks++ }
    END { exit !(seen == 1 && swaps == 2 && checks >= 4) }
' rust/*.rs
