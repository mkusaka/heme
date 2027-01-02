test "$ref_rc" = 87
# The two short-search loops are independently lexical and their whole frame no longer dispatches.
awk '
    /^pub[(]crate[)] fn f_[0-9]+_std_find_tiny_short[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /let mut bb =/ { dispatch++ }
    inside && /\047blood_loop[0-9]+: loop/ { loops++ }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    END { exit !(seen==1 && !dispatch && loops==2 && blocks>32 && blocks<=64) }
' rust/*.rs
