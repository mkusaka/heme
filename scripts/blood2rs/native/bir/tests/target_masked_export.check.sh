if [ "$ref_rc" -ne 61 ] || [ "$rs_rc" -ne 61 ]; then
    echo "expected the direct call and C export to agree at status 61, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
if [ "$(uname -s)" = Darwin ]; then
    grep -F 'rt::export_c!("probe_target_word",' rust/*.rs || return 1
elif grep -Fq 'rt::export_c!("probe_target_word",' rust/*.rs; then
    echo 'excluded OS export became a C symbol' >&2
    return 1
else
    test "$?" -eq 1 || return 1
fi
