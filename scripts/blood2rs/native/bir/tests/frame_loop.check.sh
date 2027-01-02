if [[ $rs_rc != 102 ]]; then
    printf 'loop fixture exit status: expected 102, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape one_loop 0
frame_shape two_loops 1
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_one_loop\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /blood_loop: loop \{/ { loop = 1 }
    inside && /continue .*blood_loop;/ { backedge = 1 }
    END { exit !(loop && backedge) }
' rust/*.rs
