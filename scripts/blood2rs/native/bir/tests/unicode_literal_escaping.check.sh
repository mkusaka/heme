# Compare raw bytes without displaying directional formatting controls.
[[ $ref_rc == 37 && $rs_rc == 37 && ! -s ref.err && ! -s rs.err ]] || return 1
printf 'left-\xc3\xa9-\xe2\x80\xa7\xe2\x80\xaa\xe2\x80\xab\xe2\x80\xac\xe2\x80\xad\xe2\x80\xae\xe2\x80\xaf-\xf0\x9f\x98\x80-\xe2\x81\xa5\xe2\x81\xa6\xe2\x81\xa7\xe2\x81\xa8\xe2\x81\xa9\xe2\x81\xaa-"\\\nright' > expected.bytes
cmp -s expected.bytes ref.out && cmp -s expected.bytes rs.out || return 1
for scalar in 202a 202b 202c 202d 202e 2066 2067 2068 2069; do
    grep -Fq -- "\\u{$scalar}" rust/*.rs || return 1
done
# The adjacent scalars are not directional controls; do not broadly rewrite punctuation.
for scalar in 2027 202f 2065 206a; do
    if grep -Fq -- "\\u{$scalar}" rust/*.rs; then return 1; fi
done
