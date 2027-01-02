if [[ $rs_rc != 97 ]] || [[ -s rs.out || -s rs.err ]]; then
    echo 'Expected independent UTF-8 copies at both storage sizes and exact malformed offsets' >&2
    return 1
fi
