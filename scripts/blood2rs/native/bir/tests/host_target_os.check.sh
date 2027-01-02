# Exact host tag, including an enum result that crosses a checked call.
case $(uname -s) in
    Darwin) want=81 ;;
    Linux) want=80 ;;
    *) echo 'target OS fixture needs a supported native host' >&2; return 1 ;;
esac
[[ $rs_rc == "$want" && ! -s rs.out && ! -s rs.err ]]
