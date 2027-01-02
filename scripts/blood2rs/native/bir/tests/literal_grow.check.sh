if [[ $ref_rc != 73 || $rs_rc != 73 || -s ref.err || -s rs.err ]]; then
    printf 'literal grow: expected status 73 and empty stderr, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
for row in numbers:10 words:10 manual:0 observed:0 budgeted:0; do
    fn=${row%:*}
    want=${row#*:}
    if ! awk -v fn="$fn" -v want="$want" '
        /^pub\(crate\) fn / && $0 ~ ("_probe_probe_" fn "\\(") { seen++; inside = 1 }
        /^}/ { inside = 0 }
        inside && /let reserved = / { reserves++ }
        inside && /if header.len >= header.cap/ { growth++ }
        inside && /let item = home.read\(\).data.element\(/ {
            if (!reserves || !index($0, ".data.element(" count+0 "usize)") || !index($0, "home.set_len(" count+1 "u64)")) bad=1
            count++
        }
        END { exit !(seen == 1 && count == want && reserves == (want > 0) && (!want || !growth) && !bad) }
    ' rust/*.rs; then
        printf 'literal grow: unexpected positioned push sequence in %s (expected %s direct pushes)\n' "$fn" "$want" >&2
        return 1
    fi
done
