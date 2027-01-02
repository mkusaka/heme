check_raw_argv() {
    local wanted=$1 native=0 generated=0
    shift
    bir_step ./reference "$@" > arg-native.out 2> arg-native.err || native=$?
    bir_step ./rust/program "$@" > arg-rust.out 2> arg-rust.err || generated=$?
    if [[ $native != "$wanted" || $generated != "$wanted" ]]; then
        printf 'raw argv: expected status %s; Blood %s, Rust %s\n' "$wanted" "$native" "$generated" >&2
        return 1
    fi
    diff -u arg-native.out arg-rust.out || return 1
    diff -u arg-native.err arg-rust.err
}

# The runner already compared the no-argument invocation with native Blood.
test "$rs_rc" = 17 || return 1
raw_word=$(printf '\377q')
check_raw_argv 47 "$raw_word" || return 1
check_raw_argv 19 q || return 1
check_raw_argv 23 "$raw_word" extra || return 1
