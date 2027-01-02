# Run the same two executables with a dynamic index one past the baked array.
[[ $ref_rc == 89 && $rs_rc == 89 && ! -s ref.out && ! -s ref.err ]] || return 1
baked_ref_rc=0
baked_rs_rc=0
bir_step ./reference past-end > baked-ref.out 2> baked-ref.err || baked_ref_rc=$?
bir_step ./rust/program past-end > baked-rust.out 2> baked-rust.err || baked_rs_rc=$?
[[ $baked_ref_rc == 101 && $baked_rs_rc == 101 && ! -s baked-ref.out ]] || return 1
cmp baked-ref.out baked-rust.out || return 1
cmp baked-ref.err baked-rust.err || return 1
grep -Fx 'blood trap: bounds_check in probe:probe.lookup at src/probe.blood:23: index 256 out of bounds for len 256' baked-rust.err || return 1

# The readonly source reads a value directly; the independently writable local still copies.
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_lookup[(]/ { lookup++; active = 1 }
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_changed[(]/ { changed++; active = 2 }
    /^}/ { active = 0 }
    active == 1 && /rt::check_baked_extent::/ {
        extents++; extent = NR
        if (match($0, /&BC[0-9]+/)) checked_blob = substr($0, RSTART, RLENGTH)
    }
    active == 1 && /rt::read_baked_at::/ {
        direct++; projected = NR
        if (match($0, /&BC[0-9]+/)) loaded_blob = substr($0, RSTART, RLENGTH)
    }
    active == 1 && /rt::read_baked::/ { unexpected++ }
    active == 2 && /rt::read_baked::/ { copy++ }
    active == 2 && /rt::read_baked_at::/ { unexpected++ }
    END {
        exit !(lookup == 1 && changed == 1 && direct == 1 && copy == 1 && unexpected == 0 \
               && extents == 1 && extent < projected && checked_blob != "" && checked_blob == loaded_blob)
    }
' rust/*.rs || return 1
