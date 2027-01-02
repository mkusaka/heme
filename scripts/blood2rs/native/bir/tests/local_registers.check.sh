if [[ $rs_rc != 23 ]]; then
    printf 'scalar/call fixture exit status: expected 23, got %s\n' "$rs_rc" >&2
    exit 1
fi
# Exercise a plain scalar chain and a value whose unsupported call use retains a home.
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_scalar_chain\(/ { inside = 1 }
    /^pub\(crate\) fn f_[0-9]+_probe_probe_call_boundary\(/ { inside = 2 }
    /^}/ { inside = 0 }
    inside == 1 && /^ *let r[0-9]+: u64 = / { plain++ }
    inside == 2 && /probe_probe_scalar_chain\(r[0-9]+\./ { call = 1 }
    END { exit !(plain >= 2 && call) }
' rust/*.rs || { echo 'expected local scalar bindings and a checked call register home' >&2; exit 1; }
