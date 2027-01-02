frame_shape main 0
if RUSTC=/usr/bin/false "$here/convert.sh" "$bir" "$PWD/bir-db" '' rust-build-failed > rust-build-failed.log 2>&1; then
    echo 'expected a failure of the Rust compiler' >&2; return 1
fi
grep -F 'Rust program for probe.main' rust-build-failed.log
[[ -z $(find rust-build-failed -mindepth 1 -print -quit) ]]
if BLOOD_B2R_STRICT_ENTRY=invalid "$here/convert.sh" "$bir" "$PWD/bir-db" '' rust-invalid-startup > rust-invalid-startup.log 2>&1; then
    echo 'expected the invalid startup selector to be refused' >&2; return 1
fi
grep -F 'BLOOD_B2R_STRICT_ENTRY must be 0 or 1' rust-invalid-startup.log
[[ -z $(find rust-invalid-startup -mindepth 1 -print -quit) ]]
