# The second bounds check must win over the first buffer's detach allocation.
if [[ -f ref.err ]]; then
    status=$ref_rc
else
    status=0
    bir_step ./reference >ref.out 2>ref.err || status=$?
fi
[[ $status == 101 ]] || return 1
grep -F 'index 2 out of bounds for len 2' ref.err
