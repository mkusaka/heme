# The wide parent and inner loop both use the same dominator construction.
frame_shape wide_nested 0
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_wide_nested[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_loop[0-9]+: loop/ { loops++ }
    inside && /continue \047blood_loop[0-9]+;/ { backs++ }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    END { exit !(seen==1 && loops==2 && backs>=2 && blocks>96) }
' rust/*.rs
