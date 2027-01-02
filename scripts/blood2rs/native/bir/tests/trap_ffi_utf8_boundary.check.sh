[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out && ! -s rs.out ]] || return 1
printf '%s\n' 'blood trap: utf8_boundary in <std.rt> (expr 0)' \
    'hint: slice at a character boundary (`s.get_view`, `s.is_char_boundary`, `s.floor_char_boundary`, `s.chars()`, `s.char_indices()`), or validate raw UTF-8 bytes from buffers/FFI with `std.bytes.validate_utf8`' > expected.err
cmp -s expected.err ref.err && cmp -s expected.err rs.err || return 1
for image in ./reference ./rust/program; do
    rc=0; bir_step "$image" ok > valid.out 2> valid.err || rc=$?
    [[ $rc == 26 && ! -s valid.out && ! -s valid.err ]] || return 1
    rc=0; bir_step "$image" past > past.out 2> past.err || rc=$?
    [[ $rc == 101 && ! -s past.out ]] && cmp -s expected.err past.err || return 1
done
