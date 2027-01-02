if [[ $rs_rc != 102 ]]; then
    printf 'loop fixture exit status: expected 102, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape one_loop 0
frame_shape two_loops 1
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_one_loop\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /blood_loop: loop \{/ { loop = 1 }
    inside && /continue .*blood_loop;/ { backedge = 1 }
    END { exit !(loop && backedge) }
' rust/*.rs
# The two-loop frame retains its conditional dispatch but has straight-line chains.
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_two_loops\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /^        [0-9]+ => \{$/ { chain = 1; scopes = 0 }
    inside && chain && /^        \{ \/\// { if (++scopes > 1) fused = 1 }
    inside && /^            bb = if / { branch = 1 }
    inside && /^        [0-9]+ => \{ \/\// { chain = 0 }
    END { exit !(fused && branch) }
' rust/*.rs
