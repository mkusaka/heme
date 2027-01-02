# The let-else branch skips the empty item and preserves the original heap-backed word.
[[ $ref_rc == 68 && $rs_rc == 68 && ! -s ref.out && ! -s ref.err ]] || return 1
