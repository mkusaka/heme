#!/usr/bin/env bash
# Run from the Blood workspace (a private copy if the compiler writes there).
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# != 4 )); then echo 'usage: convert.sh BLOOD_BIR DATABASE ENTRY NEW_OUTPUT_DIRECTORY (empty ENTRY: package default)' >&2; exit 2; fi
here=$(cd "$(dirname "$0")" && pwd)
bir=$(realpath "$1")
db=$2
entry=$3
out=$4
mkdir "$out"
# Use a staging directory in the owned output directory. Do not publish an executable
# or source after a refusal (including compiler or rustc crashes).
tmp=$(mktemp -d "$out/.stage.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
set --
if [[ -n $entry ]]; then set -- "$entry"; fi
bir_step env BLOOD_B2R_EMIT_RUST=1 "$bir" build --offline --emit-ir --db "$db" -o "$tmp/main.rs" "$@"
[[ -s "$tmp/main.rs" ]]
bir_step "${RUSTC:-rustc}" --crate-name rt --crate-type=rlib --edition=2024 "$here/rt/src/lib.rs" -o "$tmp/librt.rlib"
bir_step "${RUSTC:-rustc}" --crate-name blood_program --edition=2024 -D unsafe-code --extern "rt=$tmp/librt.rlib" "$tmp/main.rs" -o "$tmp/program"
[[ -x "$tmp/program" ]]
mv "$tmp/"*.rs "$tmp/program" "$out/"
