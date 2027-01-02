#!/usr/bin/env bash
# Resolve the executable from the public driver's retained Cargo receipt.
set -euo pipefail
if (( $# != 1 )); then
    echo 'usage: cargo-artifact.sh CONVERTED_PROJECT' >&2
    exit 2
fi
out=$(realpath "$1")
receipt=$out/cargo-build.jsonl
if [[ ! -s $receipt ]]; then
    printf 'missing Cargo build receipt: %s\n' "$receipt" >&2
    exit 1
fi
# A sentinel keeps command substitution from trimming newlines in the path.
if ! binary=$("${JQ:-jq}" -sejr --arg source "$out/src/main.rs" '
    if (.[-1] | .reason == "build-finished" and .success == true) and
        ([.[] | select(.reason == "build-finished")] | length) == 1 then
        [.[] | select(.reason == "compiler-artifact" and .target.name == "blood2rs-output" and
            .target.kind == ["bin"] and .target.src_path == $source)] |
        select(length == 1) | .[0].executable |
        select(type == "string" and length > 0 and (index("\u0000") == null)) | . + "\u0001"
    else empty end
' "$receipt"); then
    printf 'invalid or ambiguous Cargo build receipt: %s\n' "$receipt" >&2
    exit 1
fi
binary=${binary%$'\001'}
if [[ $binary != "$out/target/"* || ! -f $binary || ! -x $binary || ! -s $binary || $(realpath "$binary") != "$binary" ]]; then
    printf 'invalid Cargo executable in receipt: %s\n' "$binary" >&2
    exit 1
fi
printf '%s\n' "$binary"
