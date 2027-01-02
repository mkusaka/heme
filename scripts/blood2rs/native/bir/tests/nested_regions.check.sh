test "$ref_rc" = 40
frame_shape nested_scan 1
awk '
    /^pub[(]crate[)] fn f_[0-9]+_probe_probe_nested_scan[(]/ { seen++; inside=1 }
    /^}/ { inside=0 }
    inside && /\047blood_outer: loop/ { parents++ }
    inside && /\047blood_loop: loop/ { children++ }
    inside && /continue \047blood_outer/ { backs++ }
    inside && /bb = [0-9]+; break \047blood_outer/ { exits++ }
    END { exit !(seen==1 && parents==1 && children==1 && backs>=1 && exits>=1) }
' rust/*.rs

native_trap=0
rust_trap=0
bir_step ./reference trap > native-trap.out 2> native-trap.err || native_trap=$?
bir_step ./rust/program trap > rust-trap.out 2> rust-trap.err || rust_trap=$?
test "$native_trap" = 101
test "$rust_trap" = "$native_trap"
diff -u native-trap.out rust-trap.out
diff -u native-trap.err rust-trap.err
grep -q 'src/probe.blood:14$' rust-trap.err
