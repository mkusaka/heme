if [[ $rs_rc != 89 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected the bounded search to preserve hit, miss, and empty-needle results' >&2
    return 1
fi
