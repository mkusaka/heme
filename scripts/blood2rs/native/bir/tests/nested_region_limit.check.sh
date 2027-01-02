# The inner loop fits, but the wide parent must stay in dispatch.
frame_shape wide_nested 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_wide_nested[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_outer: loop/ { outer++ }
    inside && /\047blood_loop: loop/ { inner++ }
    inside && /=> \{/ { arms++ }
    END { exit !(seen==1 && outer==0 && inner==1 && arms>96) }
' rust/*.rs
