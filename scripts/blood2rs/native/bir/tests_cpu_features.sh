#!/usr/bin/env bash
# Compare native LLVM and Rust CPU masks on the actual host, not a cross-close.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source "$here/steps.sh"
if (( $# < 4 || $# > 5 )); then
    printf 'usage: %s OFFICIAL_BLOOD BLOOD_BIR PINNED_STD NEW_SCRATCH [generic|x86-64-v3]\n' "${0##*/}" >&2
    exit 2
fi
blood=$(realpath "$1")
bir=$(realpath "$2")
std=$(realpath "$3")
profile=${5:-generic}
linux_x86=false
if [[ $(uname -s) == Linux && $(uname -m) == x86_64 ]]; then linux_x86=true; fi
case $profile in
    generic) ;;
    x86-64-v3)
        if [[ $linux_x86 != true ]]; then
            echo 'x86-64-v3 CPU evidence requires a native Linux x86-64 host' >&2
            exit 2
        fi ;;
    *) echo "unsupported CPU fixture profile: $profile" >&2; exit 2 ;;
esac

mkdir "$4"
work=$(realpath "$4")
mkdir -p "$work/work/src" "$work/tmp" "$work/cache" "$work/packages" "$work/objects"
export BLOOD_CACHE_DIR="$work/cache" BLOOD_PKG_CACHE="$work/packages" BLOOD_OBJ_CACHE="$work/objects" TMPDIR="$work/tmp"
export BLOOD_BACKTRACE=0 BLOOD_STD_STORE=0 BLOOD_CPU="$profile" BLOOD_DEV_BACKEND=llvm BLOOD_B2R_STRICT_ENTRY=1
cd "$work/work"
git init -q
printf 'Workspace { toolchain: "0.0.28", members: ["std", "."] }\n' > workspace.blood
printf 'Package { name: "probe", entry: "probe.main" }\n' > package.blood
cp -Rc "$std" std 2>/dev/null || cp -R "$std" std
cp "$here/tests/host_targets/cpu_feature_mask.blood" src/probe.blood
shasum -a 256 package.blood workspace.blood src/probe.blood "$blood" "$bir" > "$work/inputs.sha256"

bir_step "$blood" build --offline --dev --db "$work/native-db" probe.main -o "$work/reference" > "$work/native-build.log" 2>&1
"$here/convert.sh" "$bir" "$work/rust-db" probe.main "$work/rust" > "$work/rust-build.log" 2>&1
if [[ $profile == generic ]]; then
    if grep -F 'BIR_CPU_FEATURES.has(' "$work/rust/"*.rs; then
        echo 'generic CPU output unexpectedly probes hardware' >&2
        exit 1
    fi
else
    grep -F 'BIR_CPU_FEATURES.has(' "$work/rust/"*.rs > "$work/feature-probes.log"
fi
shasum -a 256 "$work/reference" "$work/rust/program" "$work/rust/"*.rs > "$work/artifacts.sha256"
ref=0
rust=0
bir_step "$work/reference" > "$work/native.stdout" 2> "$work/native.stderr" || ref=$?
bir_step "$work/rust/program" > "$work/rust.stdout" 2> "$work/rust.stderr" || rust=$?
printf '%d\n' "$ref" > "$work/native.status"
printf '%d\n' "$rust" > "$work/rust.status"
if (( ref > 127 || ref != rust )) || [[ -s $work/native.stdout || -s $work/native.stderr ]]; then
    printf 'unexpected CPU fixture result: native %d, Rust %d (see %s)\n' "$ref" "$rust" "$work" >&2
    exit 1
fi
cmp "$work/native.stdout" "$work/rust.stdout"
cmp "$work/native.stderr" "$work/rust.stderr"
if [[ $profile == generic && $ref != 0 ]]; then
    echo 'generic CPU profile must report no features' >&2
    exit 1
fi

if [[ $linux_x86 == true ]]; then
    missing=0
    BLOOD_CC="$work/nonexistent-cc" "$here/convert.sh" "$bir" "$work/missing-profile-db" probe.main "$work/refused" > "$work/missing-profile.log" 2>&1 || missing=$?
    if [[ $missing != 1 ]]; then
        echo "expected a source-located CPU profile refusal (status 1), got $missing" >&2
        exit 1
    fi
    grep -E 'std/cpu/lib\.blood:[0-9]+:[0-9]+ .*CpuHas needs the checked native target feature profile' "$work/missing-profile.log"
    [[ -d $work/refused && ! -L $work/refused ]]
    published=$(find "$work/refused" -mindepth 1 -print -quit)
    [[ -z $published ]]
fi
shasum -a 256 -c "$work/inputs.sha256" > "$work/inputs-after.log"
shasum -a 256 -c "$work/artifacts.sha256" > "$work/artifacts-after.log"
printf '%s: native and Rust CPU feature mask %d, exact streams\n' "$profile" "$rust"
if [[ $profile == x86-64-v3 && $rust == 0 ]]; then
    echo 'No queried CPU feature was present; this run does not exercise a positive hardware result.'
fi
