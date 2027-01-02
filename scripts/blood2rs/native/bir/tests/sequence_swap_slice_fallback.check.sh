[[ $rs_rc == 113 && ! -s rs.out && ! -s rs.err ]] || return 1
awk '
    /[.]swap[(]/ { ordinary++ }
    /[.]swap_bytes[(]/ { byte_copy++ }
    END { exit !(ordinary >= 1 && byte_copy == 0) }
' rust/*.rs
