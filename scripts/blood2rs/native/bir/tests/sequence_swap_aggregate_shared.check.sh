[[ $rs_rc == 114 && ! -s rs.out && ! -s rs.err ]] || return 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_exchange[(]/ { body=1; seen++ }
    /^}/ { body=0 }
    body && /[.]swap_bytes[(]/ { swaps++ }
    END { exit !(seen == 1 && swaps == 1) }
' rust/*.rs
