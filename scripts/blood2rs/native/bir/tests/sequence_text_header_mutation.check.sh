if [[ $rs_rc != 100 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected original byte reads across the branch and updated text after storage promotion' >&2
    return 1
fi
