if [[ $ref_rc != 73 || $rs_rc != 73 || -s ref.err || -s rs.err ]]; then
    printf 'literal grow: expected status 73 and empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
for row in numbers:1 words:1 manual:0 observed:0 budgeted:0; do
    fn=${row%:*}
    want=${row#*:}
    if ! awk -v fn="$fn" -v want="$want" '
        /^pub\(crate\) fn / && $0 ~ ("_probe_probe_" fn "\\(") { seen++; inside = 1 }
        /^}/ { inside = 0 }
        inside && /let reserved = / { count++ }
        END { exit !(seen == 1 && count == want) }
    ' rust/*.rs; then
        printf 'literal grow: unexpected reserve count in %s (expected %s)\n' "$fn" "$want" >&2
        return 1
    fi
done
