# A wrong defer order or an incorrect failure row must not count as success,
# even if both executables return the same wrong status.
[[ $ref_rc == 48 && $rs_rc == 48 && ! -s ref.out && ! -s ref.err && ! -s rs.out && ! -s rs.err ]] || {
    echo 'expected four exact successful observations and empty streams' >&2
    return 1
}
