if [[ $rs_rc != 110 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected top-k ordering, inline and heap labels, and a live indexed value' >&2
    return 1
fi
if ! awk '
    /^pub[(]crate[)] fn .*_std_Vec_insert_top_k_/ { top=1; seen_top++ }
    /^pub[(]crate[)] fn .*_probe_probe_live_score[(]/ { live=1; seen_live++ }
    /^}/ { top=0; live=0 }
    top && /let _ = .*blood_bounds.*seq\.data\.element/ { checked_address++ }
    live && /r[0-9]+\.ptr\(\)\.write\(.*seq\.data\.element/ { live_load++ }
    END { exit !(seen_top > 0 && seen_live == 1 && checked_address > 0 && live_load > 0) }
' rust/*.rs; then
    echo 'Expected an unused top-k copy to disappear while its check and the live copy remain' >&2
    return 1
fi
