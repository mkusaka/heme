if [[ $rs_rc != 32 ]]; then
    printf 'short scan exit status: expected 32, got %s\n' "$rs_rc" >&2
    exit 1
fi
awk '
    /^pub\(crate\) fn f_[0-9]+_std_find_u32_tail\(/ { inside = 1; found++ }
    /^}/ { inside = 0 }
    inside && /let mut bb =/ { dispatch++ }
    inside && /blood_loop[0-9]+: loop \{/ { loops++ }
    inside && /continue \047blood_loop[0-9]+;/ { repeat++ }
    END { exit !(found == 1 && !dispatch && loops == 1 && repeat > 0) }
' rust/*.rs
frame_shape wide_fanout 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_wide_fanout\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    inside && /u8 => \{/ { cases++ }
    END { exit !(blocks > 64 && cases == 56) }
' rust/*.rs
# The wider acyclic caller also uses lexical forward exits, not a dispatcher.
awk '
    /^pub\(crate\) fn f_[0-9]+_std_find_in_slice\(/ { inside = 1; found++ }
    /^}/ { inside = 0 }
    inside && /let mut bb =/ { dispatch++ }
    inside && /break .*bb[0-9]+/ { forward++ }
    END { exit !(found == 1 && !dispatch && forward > 0) }
' rust/*.rs
