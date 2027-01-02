if [[ $rs_rc != 101 ]] || [[ -s rs.out ]] || [[ $(wc -l < rs.err) -ne 1 ]] ||
    ! grep -Fxq 'blood trap: bounds_check in probe:probe.byte_at at src/probe.blood:5: index 5 out of bounds for len 5' rs.err; then
    echo 'Expected the exact one-past-end text byte diagnostic' >&2
    return 1
fi
