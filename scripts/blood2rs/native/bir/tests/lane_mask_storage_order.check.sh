if [[ $rs_rc != 90 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected all mask widths to preserve the observed lane order' >&2
    return 1
fi
for lanes in 16 32 64; do
    if ! grep -Fq "rt::lane_mask::pack(rt::read_field::<_, [u8; $lanes]>" rust/*.rs; then
        echo "Missing checked byte pack for $lanes lanes" >&2
        return 1
    fi
done
if ! grep -Eq 'let mut bits = 0u64; for i in 0\.\.4usize' rust/*.rs; then
    echo 'Expected the four-lane fallback, not an out-of-range wide read' >&2
    return 1
fi
