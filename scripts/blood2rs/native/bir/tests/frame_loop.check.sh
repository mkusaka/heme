if [[ $rs_rc != 102 ]]; then
    printf 'loop fixture exit status: expected 102, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape one_loop 0
frame_shape two_loops 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_(one_loop|two_loops)\(/ { inside = 1; fn = $0 }
    /^}/ { inside = 0 }
    inside && /\047blood_loop[0-9]+: loop \{/ { loops[fn]++ }
    inside && /continue \047blood_loop[0-9]+;/ { repeat[fn]++ }
    END {
        for (fn in loops) {
            want = fn ~ /two_loops/ ? 2 : 1
            if (loops[fn] != want || repeat[fn] < want) exit 1
            seen++
        }
        exit !(seen == 2)
    }
' rust/*.rs
