frame_shape mosaic 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_mosaic\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /\047blood_loop[0-9]+: loop/ { loops++ }
    inside && /\047bb[0-9]+: \{/ { joins++ }
    inside && /match blood_term[0-9]+/ { switches++ }
    END { exit !(loops >= 3 && joins > 0 && switches > 0) }
' rust/*.rs || { echo 'Expected nested and disjoint lexical loops with checked joins and switch' >&2; return 1; }
