if [ "$ref_rc" -ne 101 ] || [ "$rs_rc" -ne 101 ]; then
    echo "expected excluded export's internal trap, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
grep -qFx 'blood trap: assertion_failed in probe:probe.target_word at src/probe.blood:3' rs.err || return 1
if grep -Fq 'rt::export_c!("probe_target_word",' rust/*.rs; then
    echo 'excluded OS export became a C symbol' >&2
    return 1
else
    test "$?" -eq 1 || return 1
fi
