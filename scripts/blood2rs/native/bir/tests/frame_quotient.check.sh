if [[ $rs_rc != 32 ]]; then
    printf 'short scan exit status: expected 32, got %s\n' "$rs_rc" >&2
    exit 1
fi
awk '
    /^pub\(crate\) fn f_[0-9]+_std_find_u32_tail\(/ { inside = 1; found++ }
    /^}/ { inside = 0 }
    inside && /let mut bb =/ { dispatch++ }
    inside && /blood_loop: loop \{/ { loops++ }
    inside && /continue .*blood_loop;/ { repeat++ }
    END { exit !(found == 1 && !dispatch && loops == 1 && repeat > 0) }
' rust/*.rs
