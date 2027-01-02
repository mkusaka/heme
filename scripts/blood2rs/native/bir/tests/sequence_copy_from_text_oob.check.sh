[[ $rs_rc == 101 ]]
grep -Fx 'blood trap: bounds_check in probe:probe.copy_past_source at src/probe.blood:5' ref.err
