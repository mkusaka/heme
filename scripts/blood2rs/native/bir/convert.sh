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
# NUL framing preserves spaces, quotes and newlines without evaluating shell text.
manifest="$tmp/main.rs.native.json"
jq=${JQ:-jq}
"$jq" -j '
    def arg: if (type == "string") and (index("\u0000") == null) then ., "\u0000"
             else error("invalid native link argument") end;
    (.linker | arg), (.macos_deployment_target | arg), (.macos_sdk_root | arg), (.args[] | arg)
' "$manifest" > "$tmp/link-args"
link_flags=()
{
    IFS= read -r -d '' linker
    IFS= read -r -d '' deployment
    IFS= read -r -d '' sdk
    if [[ -n $linker ]]; then link_flags+=(-C "linker=$linker"); fi
    while IFS= read -r -d '' arg; do link_flags+=(-C "link-arg=$arg"); done
} < "$tmp/link-args"
# Reuse the SDK and deployment target selected by the native compiler.
if [[ -n $deployment ]]; then export MACOSX_DEPLOYMENT_TARGET="$deployment"; fi
if [[ -n $sdk ]]; then export SDKROOT="$sdk"; fi
bir_runtime_rlib "$tmp/libblood_bir_rt.rlib"
bir_step "${RUSTC:-rustc}" --crate-name blood_program --edition=2024 -D unsafe-code \
    --extern "rt=$tmp/libblood_bir_rt.rlib" ${link_flags[@]+"${link_flags[@]}"} "$tmp/main.rs" -o "$tmp/program"
[[ -x "$tmp/program" ]]
mv "$tmp/"*.rs "$tmp/program" "$out/"
