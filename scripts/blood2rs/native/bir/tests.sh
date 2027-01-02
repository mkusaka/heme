#!/usr/bin/env bash
# Runs every tests/NAME.blood: Blood builds the reference, this route builds the Rust program, and stdout, stderr and the
# exit status must be equal. A new fixture needs no registration. Optional files beside it:
#   NAME.refused         the conversion must be refused; each line is a text that the refusal contains
#   NAME.native-refused  Blood itself must refuse the program with these texts
#   NAME.package         the package manifest, instead of the default one
#   NAME.check.sh        sourced in the case directory after the comparison, for further checks
# Fixtures in directories have runners of their own. Set BLOOD_BIR_HEAVY on shared hosts; BLOOD_BIR_TEST_JOBS=N runs N at once.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 4 )); then
    echo 'usage: tests.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...' >&2; exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
mkdir "$work/.passed"
here=$(cd "$(dirname "$0")" && pwd)
shift 4
export BLOOD_BACKTRACE=0

refused() { # FILE LOG: every line of FILE is in LOG
    local text
    while IFS= read -r text; do
        grep -F -- "$text" "$2" || { echo "missing in the refusal: $text" >&2; tail -20 "$2"; return 1; }
    done < "$1"
}

frame_shape() { # FUNCTION N: the fixture's function has N dispatch loops
    awk -v fn="^pub[(]crate[)] fn f_[0-9]+_probe_probe_$1[(]" -v wanted="$2" '
        $0 ~ fn { seen++; inside = 1 }
        /^}/ { inside = 0 }
        inside && /let mut bb = 0u32;/ { dispatch++ }
        END { exit !(seen == 1 && dispatch == wanted) }
    ' rust/*.rs || { echo "$1: unexpected generated Rust frame shell" >&2; return 1; }
}

run_case() {
    local name=$1 t="$here/tests/$1" ref_rc=0 rs_rc=0
    # Blood wants its caches outside of the checkout.
    export BLOOD_CACHE_DIR="$work/.$name.cache" TMPDIR="$work/.$name.tmp"
    export BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$BLOOD_CACHE_DIR/pkgs}"
    export BLOOD_OBJ_CACHE="${BLOOD_OBJ_CACHE:-$BLOOD_CACHE_DIR/objs}"
    mkdir -p "$TMPDIR" "$work/$name/src"
    cd "$work/$name"
    git init -q
    if [[ -f $t.package ]]; then cp "$t.package" package.blood
    else printf 'Package { name: "probe", entry: "probe.main", caps: [.Fs, .Stdio, .Env, .Process, .Clock, .Random, .Scheduler] }\n' > package.blood; fi
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
    cp "$t.blood" src/probe.blood
    if ! bir_step "$blood" build --offline --dev --db "$PWD/ref-db" probe.main -o "$PWD/reference" > ref.log 2>&1; then
        [[ -f $t.native-refused ]] || { echo 'Blood refuses this fixture' >&2; tail -30 ref.log; return 1; }
        refused "$t.native-refused" ref.log || return 1
    elif [[ -f $t.native-refused ]]; then echo 'Blood accepts a fixture that it should refuse' >&2; return 1; fi
    if "$here/convert.sh" "$bir" "$PWD/bir-db" probe.main rust > rust.log 2>&1; then
        if [[ -f $t.refused ]]; then
            echo "converted although $name.refused expects a refusal; remove that file if the rule is complete" >&2; return 1
        fi
    else
        [[ -f $t.refused ]] || { tail -40 rust.log; return 1; }
        refused "$t.refused" rust.log || return 1
        grep -E '[A-Za-z0-9_/]+\.blood:[0-9]+|probe\.main: ' rust.log > /dev/null || { echo 'refusal lacks a source location' >&2; return 1; }
        if [[ -e rust || -L rust ]]; then
            local published
            published=$(find rust -mindepth 1 -print -quit) || { echo 'cannot inspect refusal output' >&2; return 1; }
            [[ -d rust && ! -L rust && -z $published ]] || { echo 'refusal published generated artifacts' >&2; return 1; }
        fi
        echo "$name: refused as expected"
        : > "$work/.passed/$name"
        return
    fi
    bir_step ./reference > ref.out 2> ref.err || ref_rc=$?
    bir_step ./rust/program > rs.out 2> rs.err || rs_rc=$?
    diff -u ref.out rs.out || return 1
    diff -u ref.err rs.err || return 1
    [[ $ref_rc == "$rs_rc" ]] || { echo "exit status: Blood $ref_rc, Rust $rs_rc" >&2; return 1; }
    if [[ -f $t.check.sh ]]; then source "$t.check.sh"; fi
    echo "$name: status $rs_rc and stdout/stderr match"
    : > "$work/.passed/$name"
}

jobs=${BLOOD_BIR_TEST_JOBS:-1}
[[ $jobs =~ ^[1-9][0-9]?$ ]] || { echo 'BLOOD_BIR_TEST_JOBS must be an integer from 1 to 99' >&2; exit 2; }
cases=()
for f in "$here"/tests/*.blood; do
    n=$(basename "$f" .blood)
    if (( $# == 0 )); then cases+=("$n"); continue; fi
    # The patterns are globs on purpose.
    # shellcheck disable=SC2053
    for want in "$@"; do if [[ $n == $want ]]; then cases+=("$n"); break; fi; done
done
(( ${#cases[@]} > 0 )) || { echo 'no such fixture' >&2; exit 2; }

# A case runs outside of any condition, so that errexit works inside of it. The N runners share out the list.
for ((j = 0; j < jobs; j++)); do
    for ((i = j; i < ${#cases[@]}; i += jobs)); do
        name=${cases[i]}
        set +e; (set -e; run_case "$name") > "$work/$name.log" 2>&1; rc=$?; set -e
        if (( rc == 0 )) && [[ -f $work/.passed/$name ]]; then
            tail -1 "$work/$name.log"
            rm -rf "${work:?}/$name" "${work:?}/.$name.cache" "${work:?}/.$name.tmp"
        else
            rm -f "$work/.passed/$name"
        fi
    done &
done
wait
failed=0
for name in "${cases[@]}"; do
    if [[ ! -f $work/.passed/$name ]]; then
        echo "$name: FAILED (see $work/$name.log)"
        failed=$((failed + 1))
    fi
done
printf 'BIR probes: %s/%s passed, %s failed\n' "$((${#cases[@]} - failed))" "${#cases[@]}" "$((failed))"
(( failed == 0 ))
