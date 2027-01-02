if (( ref_rc != 96 || rs_rc != 96 )); then
    echo "expected both heap-backed payloads and the sibling field to survive, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
