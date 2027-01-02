#!/usr/bin/env bash
# Observe aligned sequence backing directly through an unchanged C slice consumer.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
source "$here/steps.sh"
if (( $# != 4 )); then
    printf 'Usage: %s OFFICIAL_BLOOD BLOOD_BIR PINNED_STD_SOURCE NEW_SCRATCH\n' "$0" >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
mkdir "$4"
work=$(realpath "$4")
export BLOOD_CACHE_DIR="$work/cache" BLOOD_OBJ_CACHE="$work/objects" BLOOD_PKG_CACHE="$work/packages"
export XDG_CACHE_HOME="$work/xdg" TMPDIR="$work/tmp" BLOOD_BACKTRACE=0
mkdir "$TMPDIR"
cp -R "$here/tests/sequence_native_alignment" "$work/case"
cd "$work/case"
cp -R "$std" ./std
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
git init -q
shasum -a 256 src/probe.blood native/alignment.c package.blood workspace.blood > "$work/inputs.sha256"
bir_step "$blood" build --offline --dev --db "$work/native-db" probe.main -o "$work/reference" > "$work/native-build.log" 2>&1
"$here/convert.sh" "$bir" "$work/bir-db" probe.main "$work/rust" > "$work/convert.log" 2>&1
shasum -a 256 "$work/reference" "$work/rust/program" > "$work/executables.sha256"
for mode in default no-cache guarded; do
    mkdir "$work/$mode"
    for kind in native rust; do
        mkdir "$work/$mode/$kind"
        cd "$work/$mode/$kind"
        bin=$work/reference
        if test "$kind" = rust; then bin=$work/rust/program; fi
        rc=0
        case $mode in
            default) bir_step env -u BLOOD_RT_NOCACHE -u BLOOD_RT_GUARD "$bin" > out 2> err || rc=$? ;;
            no-cache) bir_step env -u BLOOD_RT_GUARD BLOOD_RT_NOCACHE=1 "$bin" > out 2> err || rc=$? ;;
            guarded) bir_step env -u BLOOD_RT_NOCACHE BLOOD_RT_GUARD=1 "$bin" > out 2> err || rc=$? ;;
        esac
        printf '%s\n' "$rc" > status
        if ! test "$rc" -eq 93 || test -s out || test -s err; then
            printf '%s %s: expected status 93 and empty streams, got %s; see %s\n' "$mode" "$kind" "$rc" "$PWD" >&2
            exit 1
        fi
    done
    for stream in status out err; do cmp "$work/$mode/native/$stream" "$work/$mode/rust/$stream"; done
    printf 'sequence_native_alignment (%s): status 93 and both streams match\n' "$mode"
done
cd "$work/case"
shasum -a 256 -c "$work/inputs.sha256"
shasum -a 256 -c "$work/executables.sha256"
