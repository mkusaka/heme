if [[ $rs_rc != 101 ]] || ! grep -Fx 'blood trap: bounds_check in probe:probe.copy_from at src/probe.blood:5' rs.err; then
    echo 'Expected an empty copy with a start beyond the source length to trap' >&2
    return 1
fi
