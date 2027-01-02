if [[ $rs_rc != 101 ]]; then
    printf 'structured trap fixture exit status: expected 101, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape count_and_divide 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_count_and_divide\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /\047blood_loop[0-9]+: loop \{/ { loops++ }
    inside && /blood_trap\(/ { trap = 1 }
    END { exit !(loops > 0 && trap) }
' rust/*.rs
