if [ "$ref_rc" -ne 61 ] || [ "$rs_rc" -ne 61 ]; then
    echo "expected scalar direct calls to return 61, got Blood $ref_rc, Rust $rs_rc" >&2
    return 1
fi
if [ "$(uname -s)" = Darwin ]; then
    bir_step xcrun dyld_info -exports reference > native.exports || return 1
    bir_step xcrun dyld_info -exports rust/program > rust.exports || return 1
    # The reference is built with --dev; convert.sh uses the default Release request.
    grep -Eq ' _blood_rt_probe_public$' native.exports || return 1
    if grep -Eq ' _blood_rt_probe_public$' rust.exports; then
        echo 'Release conversion kept an unreferenced public C export' >&2
        return 1
    else
        test "$?" -eq 1 || return 1
    fi
fi
