#!/usr/bin/env bash
# Build the reviewed BIR runtime, not user- or converter-generated source.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
exec "${RUSTC:-rustc}" --crate-name blood_bir_rt --crate-type rlib --edition=2024 \
    "$here/rt/src/lib.rs" -o "$1"
