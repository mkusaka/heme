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
for tool in cargo rustc clang jq file sha256sum; do
    if ! command -v "$tool" > /dev/null; then
        printf 'verify-linux.sh requires %s\n' "$tool" >&2
        exit 2
    fi
done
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

{
    uname -sm
    rustc --version --verbose
    clang --version
    git -C "$root" rev-parse HEAD
} > "$logs/toolchain.txt"
unset BLOOD_BIR_HEAVY B2R_HEAVY B2R_CORPUS_BINARIES BLOOD_B2R_STRICT_ENTRY
mkdir "$work/compiler-cache" "$work/packages" "$work/objects" "$work/tmp"
export BLOOD_CACHE_DIR="$work/compiler-cache" BLOOD_PKG_CACHE="$work/packages"
export BLOOD_OBJ_CACHE="$work/objects" TMPDIR="$work/tmp"
export BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0 BLOOD_OFFLINE=1
export BLOOD_JOBS=${BLOOD_JOBS:-2} BLOOD_THREADS=${BLOOD_THREADS:-2}
HEME_BLOOD_SOURCES=1 "$root/scripts/build-blood.sh" "$work/pinned" hwc 2>&1 | tee "$logs/bootstrap.log"
export PATH="$work/pinned/toolchain:$PATH"
export BLOOD_STD_STORE="$work/pinned/toolchain/std-store"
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
sha256sum "$blood" "$work/bundle/blood-bir" "$work/blood2rs" "$work/bundle/std-store/sysroot.k2" > "$logs/toolchain.sha256"

# Check the immutable reference fixtures on this host as well. If the stock
# Linux output itself differs from the checked-in oracle, don't call that a
# Rust regression or silently substitute a freshly recorded oracle.
failed=0
if ! B2R_CORPUS_IN_SLOT=1 B2R_CORPUS_WORK="$work/native" \
    "$native/corpus/replay.sh" check 2>&1 | tee "$logs/native-corpus.log"; then
    failed=1
fi
export BLOOD_BIR_FRONT="$work/blood2rs" BLOOD2RS_BIR_RT="$work/bundle/rt"
export BLOOD2RS_STD_STORE="$work/bundle/std-store" BLOOD_BIR_CORPUS_JOBS=1
if ! "$here/corpus.sh" "$work/bundle/blood-bir" "$work/pinned/src/std" "$work/corpus" 2>&1 | tee "$logs/corpus.log"; then
    failed=1
fi
if (( failed != 0 )); then exit "$failed"; fi

# A successful process alone is not a complete corpus receipt.
export LC_ALL=C
for program in "$native"/corpus/[0-9][0-9]-*; do
    for case_dir in "$program"/cases/*; do
        printf 'check %s/%s (exit %s)\n' "${program##*/}" "${case_dir##*/}" "$(< "$case_dir/expected/exit")"
    done
done | sort > "$logs/expected-cases.txt"
for leg in native-corpus corpus; do
    awk '/^check [0-9][0-9]-/' "$logs/$leg.log" | sort > "$logs/$leg-cases.txt"
    diff -u "$logs/expected-cases.txt" "$logs/$leg-cases.txt"
done
file -L "$work/corpus/bin/"* > "$logs/public-executables.file"
awk '/ELF 64-bit.*x86-64/ { n++ } END { printf "Native Linux x86-64 corpus executables: %d/%d\n", n, NR; exit !(n == 12 && NR == 12) }' \
    "$logs/public-executables.file"
sha256sum "$work/corpus/bin/"* > "$logs/public-executables.sha256"
