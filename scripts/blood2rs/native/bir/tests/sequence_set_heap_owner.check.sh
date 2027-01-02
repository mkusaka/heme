if [[ $rs_rc != 96 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected allocation-free replacement and a surviving cloned old element' >&2
    return 1
fi
