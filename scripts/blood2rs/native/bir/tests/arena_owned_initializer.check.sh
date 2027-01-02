if (( ref_rc != 47 || rs_rc != 47 )); then
    echo "expected the zero-length and two-element arena cases to return 47, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
# A verified fill must not grant an arena when native startup is disabled.
legacy_rc=0
BLOOD_B2R_STRICT_ENTRY=0 bash "$here/convert.sh" "$bir" "$PWD/legacy-db" probe.main legacy-rust > legacy.log 2>&1 || legacy_rc=$?
if (( legacy_rc != 1 )); then
    echo "expected arena refusal without native startup, got $legacy_rc" >&2
    return 1
fi
grep -F 'src/probe.blood:6 ' legacy.log
grep -F 'unsupported BIR function: arena' legacy.log
test -d legacy-rust
test -z "$(find legacy-rust -mindepth 1 -print -quit)"
