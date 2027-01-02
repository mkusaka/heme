# The Blood intrinsic reaches the emitted place swap, not a std.mem.swap call.
[[ $ref_rc == 42 && $rs_rc == 42 && ! -s ref.out && ! -s ref.err ]] || return 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_exchange[(]/ { body=1; seen++ }
    /^}/ { body=0 }
    body && /[.]swap[(]/ { swaps++ }
    END { exit !(seen == 1 && swaps == 2) }
' rust/*.rs
