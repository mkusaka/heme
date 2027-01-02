if [[ $rs_rc != 101 ]]; then
    printf 'Expected the source extent trap to return 101, got %s\n' "$rs_rc" >&2
    exit 1
fi
if ! grep -Fx 'blood trap: bounds_check in probe:probe.copy_past_source at src/probe.blood:5' ref.err; then
    printf 'Missing the source extent trap at the checked copy site\n' >&2
    exit 1
fi
