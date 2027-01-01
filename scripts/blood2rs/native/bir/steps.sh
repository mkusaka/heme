#!/usr/bin/env bash
# Source from wrappers that have more than one independent compiler/test step. Set
# BLOOD_BIR_HEAVY to the shared scheduler on a shared host; do not wrap the entire script too.
bir_step() {
    if [[ -n ${BLOOD_BIR_HEAVY:-} ]]; then "$BLOOD_BIR_HEAVY" "$@"; else "$@"; fi
}

bir_runtime_rlib() {
    local here
    here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
    bir_step "${RUSTC:-rustc}" --crate-name blood_bir_rt --crate-type=rlib --edition=2024 \
        "$here/rt/src/lib.rs" -o "$1"
}
