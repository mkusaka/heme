#!/usr/bin/env bash
# Verify job: run the checked-in corpus through the public BIR command on GNU/Linux x86-64.
set -euo pipefail
if (( $# != 1 )); then
    echo 'usage: verify-linux.sh LOG_DIRECTORY' >&2
    exit 2
fi
if [[ $(uname -s)-$(uname -m) != Linux-x86_64 ]]; then
    echo 'verify-linux.sh requires a Linux x86-64 runner' >&2
    exit 2
fi
for tool in cargo rustc clang jq; do command -v "$tool" > /dev/null; done
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(git -C "$here" rev-parse --show-toplevel)
native=$here/..
mkdir -p "$1"
logs=$(realpath "$1")
work=$(mktemp -d "${RUNNER_TEMP:-/tmp}/blood2rs-linux.XXXXXXXX")
finish() {
    local status=$?
    trap - EXIT
    if [[ -d $work/corpus ]]; then
        for case_dir in "$work"/corpus/[0-9][0-9]-*; do
            [[ -d $case_dir ]] || continue
            mkdir -p "$logs/${case_dir##*/}"
            for file in convert.log replay.log rust/bir-refusal.json rust/bir-audit.json rust/cargo-failure.jsonl rust/cargo-build.jsonl; do
                if [[ -f $case_dir/$file ]]; then cp "$case_dir/$file" "$logs/${case_dir##*/}/"; fi
            done
        done
    fi
    printf '%s\n' "$status" > "$logs/status"
    rm -rf -- "$work"
    exit "$status"
}
trap finish EXIT

export BLOOD_JOBS=${BLOOD_JOBS:-2} BLOOD_THREADS=${BLOOD_THREADS:-2}
HEME_BLOOD_SOURCES=1 "$root/scripts/build-blood.sh" "$work/pinned" hwc 2>&1 | tee "$logs/bootstrap.log"
export PATH="$work/pinned/toolchain:$PATH"
export BLOOD_STD_STORE="$work/pinned/toolchain/std-store" BLOOD_CACHE_DIR="$work/compiler-cache"
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0 BLOOD_OFFLINE=1
blood="$work/pinned/toolchain/blood"
"$here/build.sh" "$blood" "$work/pinned/src" "$work/bundle" 2>&1 | tee "$logs/bundle.log"
mkdir "$work/driver-src"
cp "$native"/*.blood "$work/driver-src/"
(
    cd "$work/driver-src"
    git init -q
    "$blood" check --offline --all-errors --db "$work/driver-db"
    "$blood" build --offline --dev --db "$work/driver-db" -o "$work/blood2rs"
) 2>&1 | tee "$logs/driver.log"
export BLOOD_BIR_FRONT="$work/blood2rs" BLOOD2RS_BIR_RT="$work/bundle/rt"
export BLOOD2RS_STD_STORE="$work/bundle/std-store"
"$here/corpus.sh" "$work/bundle/blood-bir" "$work/pinned/src/std" "$work/corpus" 2>&1 | tee "$logs/corpus.log"
