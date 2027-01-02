if [[ $rs_rc != 186 ]]; then
    printf 'large frame exit status: expected 186, got %s\n' "$rs_rc" >&2
    exit 1
fi
frame_shape scan_masks 0
awk '
    /^pub\(crate\) fn f_[0-9]+_probe_probe_scan_masks\(/ { inside = 1 }
    /^}/ { inside = 0 }
    inside && /blood_loop[0-9]+: loop \{/ { loops++ }
    inside && /continue \047blood_loop[0-9]+;/ { repeat++ }
    inside && /break \047bb[0-9]+;/ { exits++ }
    END { exit !(loops == 2 && repeat >= loops && exits > 0) }
' rust/*.rs

native_trap=0
rust_trap=0
bir_step ./reference trap > native-trap.out 2> native-trap.err || native_trap=$?
bir_step ./rust/program trap > rust-trap.out 2> rust-trap.err || rust_trap=$?
test "$native_trap" = 101
test "$rust_trap" = "$native_trap"
diff -u native-trap.out rust-trap.out
diff -u native-trap.err rust-trap.err
grep -q 'src/probe.blood:15$' rust-trap.err
