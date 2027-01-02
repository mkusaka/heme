#!/usr/bin/env bash
# Controls for the standalone differential's filesystem oracle. No compiler needed.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/bir-test-file-oracle.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT

compare() { bash "$here/compare-probe-files.sh" "$1" "$2"; }
expect_status() {
    local expected=$1 actual=0
    shift
    compare "$@" > "$work/result" 2>&1 || actual=$?
    if (( actual != expected )); then
        printf 'Expected file comparator status %s, got %s: %s\n' "$expected" "$actual" "$*" >&2
        exit 1
    fi
}

for side in native rust; do
    mkdir -p "$work/$side/directory with spaces"
    printf '\000\377\n' > "$work/$side/directory with spaces/file"
    ln -s $'missing target\n' "$work/$side/link"
done
expect_status 0 "$work/native" "$work/rust"

rm "$work/rust/link"
ln -s 'missing target' "$work/rust/link"
expect_status 1 "$work/native" "$work/rust"
grep -qF 'different link target' "$work/result"
rm "$work/rust/link"
ln -s $'missing target\n' "$work/rust/link"

rm "$work/rust/directory with spaces/file"
ln -s "$work/native/directory with spaces/file" "$work/rust/directory with spaces/file"
expect_status 1 "$work/native" "$work/rust"
grep -qF 'expected a regular file' "$work/result"
rm "$work/rust/directory with spaces/file"
cp "$work/native/directory with spaces/file" "$work/rust/directory with spaces/file"

mkdir "$work/rust/extra directory"
expect_status 1 "$work/native" "$work/rust"
grep -qF 'expected a directory' "$work/result"
rmdir "$work/rust/extra directory"

mkfifo "$work/native/pipe" "$work/rust/pipe"
expect_status 1 "$work/native" "$work/rust"
grep -qF 'unsupported special file' "$work/result"
ln -s "$work/native" "$work/link-to-native"
expect_status 2 "$work/link-to-native" "$work/rust"

printf '%s\n' 'Probe file oracle: one matching tree and five refusal controls passed'
