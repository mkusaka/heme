#!/usr/bin/env bash
# Bootstrap only: the compiled Blood runner owns all test assertions.
set -euo pipefail
umask 077
if [[ $# != 6 ]]; then
    echo 'usage: run.sh FRESH_OUT BLOOD_BIN BLOOD_SOURCE SWITCHBLADE_SOURCE CURRENT_NATIVE RUSTC' >&2
    exit 2
fi
here=$(cd "$(dirname "$0")" && pwd -P)
out=$1; blood=$2; blood_source=$3; switchblade=$4; native=$5; rustc=$6
for arg in "$@"; do [[ $arg = /* ]] || { echo 'use absolute paths' >&2; exit 2; }; done
mkdir -- "$out"
out=$(cd "$out" && pwd -P)
data=$out/data
original=$out/original
legacy=$here/../../../experimental/compiler-facts/instance-origin/consumer/multifile/legacy-refusal-controls
mkdir "$data" "$original" "$data/fixture-workspace" "$out/runner-source"
cp "$here/data/"*.json "$data/"
xz -dc "$here/data/legacy-inputs.tar.xz" | tar -xf - -C "$data"
(cd "$data/v5-source"; shasum -a 256 -c "$here/data/v5-source.sha256")
# Reproduce the pinned historical workspace projection, never a mutable
# checkout. Manifest mode independently authenticates the whole source tree.
blood_rev=c3b7430d145ebedb7248e0b92a86780d14c8c211
switchblade_rev=2398cb866bc79787ecbebb255540b96c3591e1c4
git --no-replace-objects -C "$switchblade" archive "$switchblade_rev" | tar -xf - -C "$original"
git --no-replace-objects -C "$blood_source" archive "$blood_rev" std | tar -xf - -C "$original"
cp "$here/data/projected-workspace.txt" "$original/workspace.blood"
cp -R "$legacy/v7-r5b/fixture/app" "$legacy/v7-r5b/fixture/workspace.blood" "$data/fixture-workspace/"
cp -R "$original/std" "$data/fixture-workspace/std"
cp "$here/"*.blood "$out/runner-source/"
export BLOOD_CACHE_DIR="$out/blood-cache" BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
export BLOOD_STD_STORE="${BLOOD_STD_STORE:-$(dirname "$blood")/std-store}"
export BLOOD_JOBS=1 BLOOD_THREADS=1 LC_ALL=C
build() (
    cd "$1"
    git init -q
    "$blood" check --offline --all-errors --db "$2-db"
    "$blood" build --offline --dev --db "$2-db" -o "$2"
)
build "$out/runner-source" "$out/regression"
build "$data/v5-source" "$out/v5"
"$out/regression" --refusals "$native" "$out/v5" "$data" "$original" "$out/results"
mkdir "$out/smoke-work"
xz -dc "$here/data/smoke-reports.tar.xz" | tar -xf - -C "$out/smoke-work"
for fixture in arithmetic branches equality; do
    cp "$here/smoke/$fixture/"*.blood "$out/smoke-work/$fixture/"
    git -C "$out/smoke-work/$fixture" init -q
done
cp "$here/smoke/driver.rs" "$out/smoke-work/"
"$out/regression" --smoke "$native" "$blood" "$rustc" "$out/smoke-work"

# The archive contains stages and reports, not generated Rust. Restore the
# std tree of the exact compiler revision before authenticating each manifest.
mkdir "$out/scopes"
xz -dc "$here/data/scopes.tar.xz" | tar -xf - -C "$out/scopes"
git --no-replace-objects -C "$blood_source" archive "$blood_rev" std > "$out/std.tar"
for scope in spring matcher color calc; do
    tar -xf "$out/std.tar" -C "$out/scopes/$scope/workspace"
done

root=$(cd "$here/../../../../.." && pwd -P)
corpus="$root/scripts/blood2rs/native/corpus"
mkdir "$out/corpus-data"
xz -dc "$here/data/corpus-reports.tar.xz" | tar -xf - -C "$out/corpus-data"
corpus_workspace="$out/corpus-data/workspace"
tar -xf "$out/std.tar" -C "$corpus_workspace"
rm "$out/std.tar"
mkdir "$corpus_workspace/programs"
for program in "$corpus"/[0-9][0-9]-*; do
    package="$corpus_workspace/programs/${program##*/}"
    mkdir "$package"
    cp "$program/"*.blood "$package/"
    for host_source in "$program/"*.c; do
        if [[ -f "$host_source" ]]; then cp "$host_source" "$package/"; fi
    done
done
cargo=$(dirname "$rustc")/cargo
RUSTC="$rustc" "$cargo" build --locked --manifest-path "$root/Cargo.toml" \
    --target-dir "$out/runtime" -p heme-rt -p heme-math
"$out/regression" --scopes "$native" "$rustc" "$out/runtime/debug" "$out/scopes" "$out/scope-results"
"$out/regression" --corpus "$native" "$rustc" "$out/runtime/debug" "$out/corpus-data" "$corpus" "$out/corpus-results"
