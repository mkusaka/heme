if [[ $rs_rc != 101 ]] || ! grep -Fx 'blood trap: requires_violation in std.text.find_sub_in at std/text/ops.blood:36' rs.err; then
    echo 'Expected the substring search contract to trap before scanning' >&2
    return 1
fi
