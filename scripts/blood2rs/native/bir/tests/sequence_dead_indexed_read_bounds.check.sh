if [[ $rs_rc != 101 ]] || [[ -s rs.out || $(wc -l < rs.err) -ne 1 ]] ||
    ! grep -Fxq 'blood trap: bounds_check in probe:probe.compare_at at src/probe.blood:10: index 2 out of bounds for len 2' rs.err; then
    echo 'Expected the original indexed guard to trap before the comparator call' >&2
    return 1
fi
if ! awk '
    /^pub[(]crate[)] fn .*_probe_probe_compare_at[(]/ { body=1; seen++ }
    /^}/ { body=0 }
    body && /let _ = .*blood_bounds.*seq\.data\.element/ { checked_address++ }
    END { exit !(seen == 1 && checked_address > 0) }
' rust/*.rs; then
    echo 'Expected the bounds trap to exercise an address-only indexed read' >&2
    return 1
fi
