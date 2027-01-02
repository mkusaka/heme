[[ $rs_rc == 54 ]]
grep -E '(^|/)src/probe\.blood:4: 20$' rs.err
grep -E '(^|/)src/probe\.blood:5: 34$' rs.err
[[ $(wc -l < rs.err) -eq 2 ]]
