test "$ref_rc" = 147
frame_shape fold_choices 0
# The old wide-label fixture keeps all 91 blocks with one loop and lexical exits.
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_fold_choices[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_loop[0-9]+: loop/ { loops++ }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    inside && /break \047bb[0-9]+/ { breaks++ }
    END { exit !(seen==1 && loops==1 && blocks==91 && breaks==42) }
' rust/*.rs
