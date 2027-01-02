test "$ref_rc" = 147
frame_shape fold_choices 0
# The region exceeds the old total-label cap, but labels open as needed inside its loop.
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_fold_choices[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_loop: loop/ { loops++; block_seen=0; in_loop=1 }
    inside && in_loop && /\/\/ "b[0-9]+"/ { block_seen=1 }
    inside && /\047bb[0-9]+: \{/ { labels++; if (block_seen) delayed++ }
    END { exit !(seen==1 && loops==1 && labels>48 && delayed>48) }
' rust/*.rs
