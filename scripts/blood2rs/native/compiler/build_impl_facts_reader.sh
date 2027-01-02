#!/usr/bin/env bash
# Build from the prepared r3b exporter source, never in its own checkout or DB.
# On a shared host run this script through the long build slot.
set -euo pipefail
[[ $# == 3 || ( $# == 4 && ( $4 == --literal-derives || $4 == --simd-layout || $4 == --record-json ) ) ]] || { echo 'usage: build_impl_facts_reader.sh BLOOD PREPARED_R3B_SRC NEW_OUT [--literal-derives|--simd-layout|--record-json]' >&2; exit 2; }
case "$1" in /*) ;; *) echo 'use the absolute Blood executable path' >&2; exit 2;; esac
blood=$1
source=$(cd "$2" && pwd -P)
parent=$(cd "$(dirname "$3")" && pwd -P)
out="$parent/$(basename "$3")"
case "$out" in "$source"|"$source"/*) echo 'output must be outside the prepared source' >&2; exit 2;; esac
here=$(cd "$(dirname "$0")" && pwd -P)
mkdir "$out"
cp -R "$source" "$out/src"
cd "$out/src"
git apply --check "$here/impl-method-access-extension.patch"
git apply "$here/impl-method-access-extension.patch"
if [[ $# == 4 ]]; then
    git apply "$here/facts-deep-type-slots.patch"
    git apply "$here/literal-derive-method-extension.patch"
fi
if [[ ${4:-} == --simd-layout ]]; then
    git apply "$here/native-abi-contract.patch"
    cp "$here/native_abi_layout.blood.in" compiler/emit/native_abi_layout.blood
    cp "$here/native_abi_contract.blood.in" compiler/drive/native_abi_contract.blood
fi
if [[ ${4:-} == --record-json ]]; then
    git apply "$here/derived-method-signature-extension.patch"
    git apply "$here/field-bool-attribute-extension.patch"
fi
export BLOOD_CACHE_DIR="$out/cache"
"$blood" --db "$out/db" build --offline --dev blood.drive.facts_main -o "$out/blood-facts"
