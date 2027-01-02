# Invalid projected inout must trap before copying or scheduling the baked elements.
[[ $ref_rc == 101 && $rs_rc == 101 && ! -s ref.out ]] || return 1
grep -Fxq 'blood trap: bounds_check in probe:probe.edit at src/probe.blood:16: index 2 out of bounds for len 2' ref.err
