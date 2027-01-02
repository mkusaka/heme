# The write succeeds without changing either original baked element.
[[ $ref_rc == 42 && $rs_rc == 42 && ! -s ref.out && ! -s ref.err ]] || return 1
