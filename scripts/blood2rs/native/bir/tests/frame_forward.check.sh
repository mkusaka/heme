frame_shape choose 0
frame_shape cycle 1
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_choose\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /if .*break .*else .*break / { branch = 1 }
    inside && /^            break / { jump = 1 }
    END { exit !(branch && jump) }
' rust/*.rs
