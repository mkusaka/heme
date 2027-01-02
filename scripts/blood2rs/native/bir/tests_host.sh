#!/usr/bin/env bash
# Compare sealed host intrinsics using a private std tree. Native ABI controls run
# in their matching FFI packages so the negative still reaches the checked ABI.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 )); then
    echo 'usage: tests_host.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...' >&2
    exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
here=$(cd "$(dirname "$0")" && pwd)
fixtures="$here/tests/host_unit"
shift 4
export BLOOD_BACKTRACE=0

compare_executions() {
    local name=$1 want=$2 ref_rc=0 rs_rc=0
    shift 2
    bir_step ./reference "$@" > ref.out 2> ref.err || ref_rc=$?
    bir_step ./rust/program "$@" > rs.out 2> rs.err || rs_rc=$?
    diff -u ref.out rs.out
    diff -u ref.err rs.err
    if [[ $ref_rc != "$rs_rc" || $rs_rc != "$want" ]]; then
        echo "$name: exit status Blood $ref_rc, Rust $rs_rc, expected $want" >&2; return 1
    fi
    echo "$name: status $rs_rc and stdout/stderr match"
}

run_case() {
    local name=$1 want probe=std/host_bir_probe.blood rust_files
    local -a probe_args=()
    case $name in
        host_memory) want=26;;
        host_platform) want=28;;
        host_trap) want=101;;
        host_borrow) want=29;;
        host_state_tls) want=30;;
        host_state_dynamic) want=46;;
        host_cells) want=32;;
        host_argv) want=33; probe_args=(one 'two words');;
        host_raw_slice) want=34;;
        host_parts) want=35;;
        host_atomic_cells) want=36;;
        host_job_run) want=38;;
        host_cell_io) want=39;;
        host_cell_owned) want=41;;
        host_guarded_free) want=40;;
        host_guarded_active) want=71;;
        host_clock) want=45;;
        host_arena_owned) want=48;;
        host_arena_pre_adopt) want=49;;
        host_pool_fork) want=42;;
        host_crypto_aes_ctr) want=46;;
        host_crypto_aes_ctr_bounds|host_crypto_ghash_bounds|host_crypto_sha256_bounds|host_crypto_sha512_bounds) want=101;;
        host_state) want=refusal;;
        host_ffi_handle_null|host_ffi_writable_bool|host_ffi_writable_tagged_record)
            local suite
            case $name in
                host_ffi_handle_null) suite=handles;;
                host_ffi_writable_bool) suite=slices;;
                host_ffi_writable_tagged_record) suite=record_ptr;;
            esac
            "$here/tests_native_$suite.sh" "$blood" "$bir" "$std" "$work/$name"
            echo "$name: checked by its native package"
            return;;
        *) echo "$name: missing a host fixture expectation" >&2; return 1;;
    esac
    export BLOOD_CACHE_DIR="$work/.$name.cache" TMPDIR="$work/.$name.tmp"
    export BLOOD_PKG_CACHE="$BLOOD_CACHE_DIR/packages" BLOOD_OBJ_CACHE="$BLOOD_CACHE_DIR/objects"
    mkdir -p "$TMPDIR" "$BLOOD_PKG_CACHE" "$BLOOD_OBJ_CACHE" "$work/$name/src"
    cd "$work/$name"
    /usr/bin/git init -q
    case $name in
        host_clock) printf 'Package { name: "probe", entry: "probe.main", caps: [.Clock] }\n';;
        host_pool_fork) printf 'Package { name: "probe", entry: "probe.main", caps: [.Scheduler, .Clock] }\n';;
        *) printf 'Package { name: "probe", entry: "probe.main" }\n';;
    esac > package.blood
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
    if [[ $name == host_arena_* || $name == host_pool_fork ]]; then
        cp "$fixtures/$name.blood" src/probe.blood
    else
        printf 'namespace probe;\npub fn main() -> u8 { std.host_probe.probe() }\n' > src/probe.blood
        cp "$fixtures/$name.blood" "$probe"
    fi
    bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference
    if [[ $want == refusal ]]; then
        # This fixture tests the absence of the native startup plan, even when
        # positive fixtures in the same run opt into the strict C entry.
        if BLOOD_B2R_STRICT_ENTRY=0 "$here/convert.sh" "$bir" bir-db probe.main rust > refusal.log 2>&1; then
            echo "$name: expected source-located arena state refusal" >&2; return 1
        fi
        grep -E 'std/host_bir_probe.blood:[0-9]+:[0-9]+.*RtStateGet.*needs native process-entry or arena state' refusal.log
        if ! rust_files=$(find rust -mindepth 1 -print -quit) || [[ -n $rust_files ]]; then
            echo "$name: expected an empty Rust output directory after refusal" >&2
            return 1
        fi
        echo "$name: refused as expected"
        return
    fi
    if [[ ${BLOOD_BIR_HOST_FRAGMENT:-0} == 1 ]]; then
        "$here/inventory.sh" "$bir" bir-db probe.main coverage fragment
    fi
    "$here/convert.sh" "$bir" bir-db probe.main rust
    if [[ $name == host_guarded_active ]]; then
        unset BLOOD_RT_GUARD BLOOD_RT_GUARD_UNDERFLOW BLOOD_RT_GUARD_QUARANTINE
        compare_executions "$name (disabled)" 72
        BLOOD_RT_GUARD=1 BLOOD_RT_GUARD_QUARANTINE=16 compare_executions "$name (enabled)" "$want"
    else
        compare_executions "$name" "$want" ${probe_args[@]+"${probe_args[@]}"}
    fi
}

# Retain the short aliases used by the scoped host probes.
patterns=()
for hint in "$@"; do
    case $hint in
        state) patterns+=(host_state_tls host_state);;
        job) patterns+=(host_job_run);;
        host_*|'*') patterns+=("$hint");;
        *) patterns+=("host_${hint//-/_}");;
    esac
done
cases=()
for fixture in "$fixtures"/*.blood; do
    name=$(basename "$fixture" .blood)
    if (( $# == 0 )); then cases+=("$name"); continue; fi
    for pattern in "${patterns[@]}"; do
        # The right-hand side intentionally accepts shell patterns.
        # shellcheck disable=SC2053
        if [[ $name == $pattern ]]; then cases+=("$name"); break; fi
    done
done
(( ${#cases[@]} > 0 )) || { echo 'no such host fixture' >&2; exit 2; }
failed=0
for name in "${cases[@]}"; do
    set +e
    (set -e; run_case "$name") > "$work/$name.log" 2>&1
    rc=$?
    set -e
    if (( rc == 0 )); then
        tail -1 "$work/$name.log"
        if [[ ${BLOOD_BIR_HOST_KEEP:-0} != 1 ]]; then
            rm -rf -- "$work/$name" "$work/.$name.cache" "$work/.$name.tmp"
        fi
    else
        echo "$name: FAILED (see $work/$name.log)"
        failed=$((failed + 1))
    fi
done
printf 'BIR host probes: %s/%s passed, %s failed\n' "$((${#cases[@]} - failed))" "${#cases[@]}" "$failed"
(( failed == 0 ))
