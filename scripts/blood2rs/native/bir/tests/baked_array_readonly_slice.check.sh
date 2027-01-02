# A readonly slice still needs an address. It must lend the copied local, not a
# value-only projection or a writable Rust pointer into the immutable global.
[[ $ref_rc == 73 && $rs_rc == 73 ]] || return 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_sliced[(]/ { seen++; inside = 1 }
    /^}/ { inside = 0 }
    inside && /rt::read_baked::/ { copy++ }
    inside && /rt::read_baked_at::/ { direct++ }
    inside && /let base = s[0-9]+; let seq = rt::Slice/ { local_lend++ }
    END { exit !(seen == 1 && copy == 1 && direct == 0 && local_lend == 1) }
' rust/*.rs || return 1

slice_ref_rc=0
slice_rust_rc=0
bir_step ./reference past-end > slice-ref.out 2> slice-ref.err || slice_ref_rc=$?
bir_step ./rust/program past-end > slice-rust.out 2> slice-rust.err || slice_rust_rc=$?
[[ $slice_ref_rc == 101 && $slice_rust_rc == 101 && ! -s slice-ref.out ]] || return 1
cmp slice-ref.out slice-rust.out || return 1
cmp slice-ref.err slice-rust.err || return 1
grep -Fx 'blood trap: bounds_check in probe:probe.sliced at src/probe.blood:8: index 2 out of bounds for len 2' slice-rust.err || return 1
