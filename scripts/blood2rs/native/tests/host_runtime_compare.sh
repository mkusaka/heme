#!/usr/bin/env bash
# Run through heavy. Compare pinned Blood's host providers with heme-rt.
set -euo pipefail
umask 077
if [[ $# != 4 ]]; then
    echo 'usage: host_runtime_compare.sh BLOOD RUSTC RUNTIME_DEBUG_DIR FRESH_OUT' >&2
    exit 2
fi
for path in "$@"; do
    [[ $path = /* ]] || { echo 'use absolute paths' >&2; exit 2; }
done
here=$(cd "$(dirname "$0")" && pwd -P)
work=$4
mkdir "$work" "$work/source"
cp "$here/host_runtime_probe.blood" "$work/source/main.blood"
printf '%s\n' 'Package { name: "host-runtime-probe", entry: "host_runtime_probe.main", caps: [.Env, .Fs, .Stdio] }' > "$work/source/package.blood"
(
    cd "$work/source"
    git init -q
    BLOOD_CACHE_DIR="$work/blood-cache" "$1" --db "$work/db" build --offline --dev -o "$work/blood-probe"
)
# Cargo can use either deps/ or per-unit artifact directories.
search=()
while IFS= read -r dir; do search+=(-L "dependency=$dir"); done < <(
    find "$3" -type f -name 'lib*-*.rlib' -exec dirname '{}' \; | LC_ALL=C sort -u
)
runtime=()
while IFS= read -r library; do runtime+=("$library"); done < <(
    find "$3" -type f -name 'libheme_rt-*.rlib'
)
[[ ${#runtime[@]} == 1 ]] || { echo 'expected one heme-rt rlib from a fresh Cargo build' >&2; exit 2; }
"$2" --edition 2024 "${search[@]}" --extern "heme_rt=${runtime[0]}" \
    "$here/host_runtime_probe.rs" -o "$work/rust-probe"

printf 'input\000\377\n' > "$work/input"
printf 'stderr\000\377line\n' > "$work/expected-stderr"
for case in present empty; do
    args=()
    if [[ $case == present ]]; then args=('' 'two words' $'tab\t雪'); fi
    for route in blood rust; do
        private="$work/$case-$route"
        mkdir -p "$private"/{home,tmp,files}
        printf 'café\n' > "$private/files/text.txt"
        printf '\377' > "$private/files/malformed.txt"
        rc=0
        (
            cd "$private/files"
            env -i PATH=/usr/bin:/bin HOME="$private/home" CFFIXED_USER_HOME="$private/home" \
                TMPDIR="$private/tmp" LC_ALL=C TZ=UTC B2R_PROBE_PRESENT='value 雪' B2R_PROBE_EMPTY= \
                "$work/$route-probe" ${args[@]+"${args[@]}"} < "$work/input" \
                > "$private/stdout" 2> "$private/stderr"
        ) || rc=$?
        printf '%s\n' "$rc" > "$private/exit"
        if [[ $rc != 17 ]]; then
            printf '%s/%s: expected exit 17, got %s\n' "$case" "$route" "$rc" >&2
            exit 1
        fi
        cmp "$private/files/copy.bin" "$work/input"
    done
    expected="$work/$case-expected-stdout"
    {
        if [[ $case == present ]]; then
            printf 'argument 0 0:\nargument 1 9:two words\nargument 2 7:tab\t雪\nargument 3 absent\n'
        else
            printf 'argument %s absent\n' 0 1 2 3
        fi
        printf 'present 9:value 雪\nempty 0:\nmissing absent\n'
        printf 'hidden variable absent\nhidden argument absent\ninner host 9:value 雪\nouter scope absent\nrestored host 9:value 雪\n'
        printf 'text.txt 6:café\n\nmalformed.txt malformed\nabsent.txt missing:absent.txt\nread 0 2 6 0\n'
        printf 'input\000\377\n'
    } > "$expected"
    cmp "$work/$case-blood/stdout" "$expected"
    cmp "$work/$case-blood/stderr" "$work/expected-stderr"
    for stream in stdout stderr exit; do cmp "$work/$case-blood/$stream" "$work/$case-rust/$stream"; done
    diff -ru "$work/$case-blood/files" "$work/$case-rust/files"
    printf '%s: exit, both streams, and files match\n' "$case"
done
