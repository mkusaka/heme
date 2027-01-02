if ! test "$rs_rc" = 95; then
    printf 'Expected literal equality checks to return 95, got %s\n' "$rs_rc" >&2
    exit 1
fi
if ! awk '
    /^pub\(crate\) fn .*_probe_probe_(empty|literal|long)\(/ { literal = 1; next }
    /^pub\(crate\) fn .*_probe_probe_both\(/ { general = 1; next }
    /^}/ { literal = 0; general = 0 }
    literal && /\.byte_eq_literal\(/ { specialized++ }
    general && /\.byte_eq\(/ { fallback++ }
    END { exit !(specialized == 3 && fallback == 1) }
' rust/*.rs; then
    printf 'Missing specialized literal comparisons or the dynamic comparison fallback\n' >&2
    exit 1
fi
