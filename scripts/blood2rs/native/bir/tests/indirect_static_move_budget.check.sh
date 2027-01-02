# The ordinary run succeeds under the checked zero-allocation budget.
if [[ $rs_rc != 135 ]]; then
    printf 'Expected static indirect Move to exit 135, got %s\n' "$rs_rc" >&2
    return 1
fi
# The invalid earlier InOut place still reaches its original bounds trap.
static_native_rc=0
static_rust_rc=0
bir_step ./reference bounds > static.native.stdout 2> static.native.stderr || static_native_rc=$?
bir_step ./rust/program bounds > static.rust.stdout 2> static.rust.stderr || static_rust_rc=$?
[[ $static_native_rc == 101 && $static_rust_rc == 101 ]] || return 1
cmp static.native.stdout static.rust.stdout || return 1
cmp static.native.stderr static.rust.stderr || return 1
grep -F 'src/probe.blood:13: index 2 out of bounds for len 2' static.rust.stderr
