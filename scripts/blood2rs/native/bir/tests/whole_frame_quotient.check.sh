# The frame has a nested region and a disjoint loop, with neither using dispatch.
frame_shape nested_scan 0
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_nested_scan[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_outer: loop/ { outers++ }
    inside && /\047blood_loop: loop/ { loops++ }
    inside && /\/\/ "b[0-9]+"/ { blocks++ }
    inside && /break \047bb[0-9]+/ { forward++ }
    END { exit !(seen==1 && outers==1 && loops==2 && blocks>64 && forward>0) }
' rust/*.rs
