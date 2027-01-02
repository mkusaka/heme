if [[ $rs_rc != 53 ]]; then
    printf 'frame fixture exit status: expected 53, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape choose 0
frame_shape cycle 1
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_choose\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /if .*break .*else .*break / { branch = 1 }
    inside && /^            break / { jump = 1 }
    END { exit !(branch && jump) }
' rust/*.rs
