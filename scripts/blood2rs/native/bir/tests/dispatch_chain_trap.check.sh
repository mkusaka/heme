if [[ $rs_rc != 101 ]]; then
    printf 'dispatch fixture exit status: expected 101, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape count_and_divide 1
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_count_and_divide\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /^        [0-9]+ => \{$/ { chain = 1; scopes = 0 }
    inside && /^        [0-9]+ => \{ \/\// { chain = 0 }
    inside && chain && /^        \{ \/\// { scopes++ }
    inside && chain && scopes > 1 && /blood_trap\(/ { trap = 1 }
    END { exit !trap }
' rust/*.rs
