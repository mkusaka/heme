#!/usr/bin/env bash
# Extended, intentionally strict differential: a converter refusal is not a pass.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
source "$here/steps.sh"
if (( $# < 4 )); then
    echo 'usage: tests_std_stress.sh OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH [NAME or GLOB]...' >&2
    exit 2
fi
blood=$(realpath "$1"); bir=$(realpath "$2"); std=$(realpath "$3")
out=$4; shift 4
fixtures=$here/tests/std_stress
cases=()
for file in "$fixtures/"*.blood; do
    [[ -f $file ]] || continue
    name=$(basename "$file" .blood)
    if (( $# == 0 )); then cases+=("$name"); continue; fi
    # The arguments after the scratch path are intentionally patterns.
    # shellcheck disable=SC2053
    for want in "$@"; do if [[ $name == $want ]]; then cases+=("$name"); break; fi; done
done
if (( ${#cases[@]} == 0 )); then echo 'no matching std stress fixtures' >&2; exit 2; fi
if ! time_limit=$(command -v timeout || command -v gtimeout); then
    echo 'std stress replay needs timeout or gtimeout to bound child execution' >&2
    exit 2
fi
mkdir "$out"
work=$(realpath "$out")
export BLOOD_BACKTRACE=0 BLOOD_THREADS=2
unset BLOOD_B2R_STRICT_ENTRY

run_case() {
    local name=$1 expected native=0 rust=0 same=1
    local case_dir=$work/$name fixture=$fixtures/$name
    expected=$(<"$fixture.exit")
    if ! [[ $expected =~ ^([0-9]|[1-9][0-9]|1[0-9][0-9]|2[0-4][0-9]|25[0-5])$ && $expected != 124 && $expected != 137 ]]; then
        echo "$name: invalid expected status (124 and 137 are reserved for timeouts)"; return 1
    fi
    export BLOOD_CACHE_DIR="$work/.$name.cache" TMPDIR="$work/.$name.tmp"
    export BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$BLOOD_CACHE_DIR/pkgs}"
    export BLOOD_OBJ_CACHE="${BLOOD_OBJ_CACHE:-$BLOOD_CACHE_DIR/objs}"
    mkdir -p "$TMPDIR" "$case_dir/src" "$case_dir/native-files" "$case_dir/rust-files"
    cd "$case_dir"
    git init -q
    printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
    if [[ -f $fixture.package ]]; then
        cp "$fixture.package" package.blood
    else
        printf 'Package { name: "probe", entry: "probe.main", caps: [.Fs, .Stdio, .Process, .Scheduler] }\n' > package.blood
    fi
    cp -Rc "$std" ./std 2>/dev/null || cp -R "$std" ./std
    cp "$fixture.blood" src/probe.blood
    if ! bir_step "$blood" build --offline --dev --db ref-db probe.main -o reference > native.log 2>&1; then
        echo "$name: native build failed"; return 1
    fi
    (cd native-files; bir_step "$time_limit" -k 5s 30s ../reference) > native.stdout 2> native.stderr || native=$?
    printf '%s\n' "$native" > native.exit
    if [[ $native == 124 || $native == 137 ]]; then
        echo "$name: native execution timed out or was killed (status $native)"; return 1
    fi
    if [[ $native != "$expected" ]]; then
        echo "$name: native status $native, expected $expected"; return 1
    fi
    if ! "$here/convert.sh" "$bir" bir-db probe.main rust > convert.log 2>&1; then
        if [[ -d rust && -z $(find rust -mindepth 1 -print -quit) ]]; then
            echo "$name: conversion or Rust build refused without publication"
        else
            echo "$name: conversion or Rust build failed with published output"
        fi
        return 1
    fi
    (cd rust-files; bir_step "$time_limit" -k 5s 30s ../rust/program) > rust.stdout 2> rust.stderr || rust=$?
    printf '%s\n' "$rust" > rust.exit
    if [[ $rust == 124 || $rust == 137 ]]; then
        echo "$name: Rust execution timed out or was killed (status $rust)"; return 1
    fi
    diff -u native.stdout rust.stdout > stdout.diff || same=0
    diff -u native.stderr rust.stderr > stderr.diff || same=0
    bash "$here/compare-probe-files.sh" native-files rust-files > files.diff 2>&1 || same=0
    if [[ $native != "$rust" || $same == 0 ]]; then
        echo "$name: behavior differs (Blood $native, Rust $rust)"; return 1
    fi
    echo "$name: native and Rust match (status $rust, streams and files)"
}

passed=0
for name in "${cases[@]}"; do
    # Keep errexit inside the case, but continue the suite after a failure.
    set +e
    (set -e; run_case "$name") > "$work/$name.log" 2>&1
    rc=$?
    set -e
    if (( rc == 0 )); then passed=$((passed + 1)); fi
    printf '%s\n' "$(tail -n 1 "$work/$name.log")"
    # Preserve sources, diagnostics, streams, exit codes and observed files.
    p=$work/$name
    rm -rf -- "$work/.$name.cache" "$work/.$name.tmp" "$p/std" "$p/ref-db" "$p/bir-db" "$p/reference" "$p/rust"
done
printf 'Std stress: %s/%s behavioral passes\n' "$passed" "${#cases[@]}"
(( passed == ${#cases[@]} ))
