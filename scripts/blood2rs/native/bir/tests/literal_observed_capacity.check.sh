if [[ $ref_rc != 76 || $rs_rc != 76 || -s ref.out || -s rs.out ]] ||
    ! grep -Eq '^[1-9][0-9]* [1-9][0-9]* [1-9][0-9]* [1-9][0-9]*$' rs.err ||
    [[ $(wc -l < rs.err) -ne 1 ]]; then
    printf 'literal capacity: expected status 76 and exactly one line of capacities, got %s/%s\n' "$ref_rc" "$rs_rc" >&2
    return 1
fi
for row in bytes:4 words:10 aligned:5 units:3; do
    fn=${row%:*}
    count=${row#*:}
    if ! awk -v fn="$fn" -v count="$count" '
        /^pub\(crate\) fn / && $0 ~ ("_probe_probe_" fn "\\(") { seen++; inside = 1 }
        /^}/ { inside = 0 }
        inside && /let reserved = / { reserves++ }
        inside && /if header.len >= header.cap/ { slow++ }
        inside && /let item = home.read\(\).data.element\(/ { direct++ }
        END { exit !(seen == 1 && reserves == 1 && direct == count && !slow) }
    ' rust/*.rs; then
        printf 'literal capacity: %s did not emit %s reserved writes\n' "$fn" "$count" >&2
        return 1
    fi
done
