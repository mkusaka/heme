# Sourced after native/Rust status and stream comparison.
if [[ $rs_rc != 78 ]]; then
    printf 'Expected a multi-worker callable round trip to exit 78, got %s\n' "$rs_rc" >&2
    return 1
fi
if ! grep -Eq '\.task_words\(\)' rust/main.rs* ||
   ! grep -Eq 'let packet_callable_.*::from_task_words\(' rust/main.rs*; then
    printf 'Missing checked callable word transport in generated packet and thunk\n' >&2
    return 1
fi
