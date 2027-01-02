# CPU capabilities vary with the selected target profile and machine. The public
# queries must still enforce the native prerequisites for the optional features.
[[ $ref_rc == 73 && $rs_rc == 73 && ! -s rs.out && ! -s rs.err ]] || return 1
