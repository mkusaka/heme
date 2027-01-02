if [[ $rs_rc != 101 ]] || ! grep -Fx 'blood trap: bounds_check in probe:probe.slice_len at src/probe.blood:5' rs.err; then
    echo 'Expected the range check to trap before the UTF-8 boundary check' >&2
    return 1
fi
