[[ $rs_rc == 117 ]] || { echo "Unexpected byte compare status: $rs_rc" >&2; return 1; }
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_compare16\(/ { inside = 16; seen16++ }
    /^pub\(crate\) fn f_[0-9]+_probe_probe_compare32\(/ { inside = 32; seen32++ }
    /^}/ { inside = 0 }
    /core::array::from_fn/ && inside == 16 { fast16++ }
    /core::array::from_fn/ && inside == 32 { fast32++ }
    /for i in 0\.\.32usize/ && inside == 32 { scalar32++ }
    END { exit !(seen16 == 1 && seen32 == 1 && fast16 == 1 && fast32 == 0 && scalar32 > 0) }
' rust/*.rs || { echo 'Expected exactly one bulk comparison only in the 16-byte case' >&2; return 1; }
