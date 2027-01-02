# Two stores through the same baked buffer must consume only one copy.
[[ $ref_rc == 42 && $rs_rc == 42 && ! -s ref.out && ! -s ref.err ]] || return 1
