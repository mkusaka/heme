# The primary diagnostic blames the trapping expression, not a machine frame.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out && ! -s rs.out ]] || return 1
cmp ref.err <(printf '%s\n' 'blood trap: bounds_check in probe:probe.inline_leaf at src/probe.blood:6: index 2 out of bounds for len 2') || return 1

# The native Darwin Dev oracle separates inline blame from physical frames.
# Do not require default converted frames until Darwin unwinding is supported.
if [[ $(uname -sm) == 'Darwin arm64' ]]; then
    check_native_inline_trace() (
        local status=0
        bir_step env "$@" ./reference > native-trace.out 2> native-trace.err || status=$?
        [[ $status == 101 && ! -s native-trace.out ]] || exit 1
        head -n 1 native-trace.err | cmp ref.err - || exit 1
        awk 'NR == 2 && $0 == "backtrace:" { header = 1 }
             NR == 3 && $1 == "#0" && $2 == "probe_probe.parent" && $3 ~ /^\(0x[0-9a-f]+\)$/ { parent = 1 }
             END { exit !(header && parent) }' native-trace.err
    )
    check_native_inline_trace -u BLOOD_BACKTRACE || return 1
    check_native_inline_trace BLOOD_BACKTRACE=00 || return 1
fi
