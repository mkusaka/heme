[[ $rs_rc == 16 ]] || { echo "Unexpected branch mix status: $rs_rc" >&2; return 1; }
frame_shape branch_mix 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_branch_mix\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    inside && /\047bb[0-9]+: \{/ { labels++ }
    END { exit !(blocks > 128 && labels > 0) }
' rust/*.rs || { echo 'Expected a wide acyclic body with lexical labels' >&2; return 1; }
