[[ $rs_rc == 99 ]] || { echo "Unexpected grouped string lookup status: $rs_rc" >&2; return 1; }
frame_shape lookup_name 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_lookup_name\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    inside && /\047bb[0-9]+: \{/ { labels++ }
    END { exit !(blocks > 128 && labels > 48) }
' rust/*.rs || { echo 'Expected a wide grouped match with delayed lexical labels' >&2; return 1; }
