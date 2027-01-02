#!/usr/bin/env bash
# Build separately so no example accidentally depends on another fixture.
set -euo pipefail
corpus=$(cd -- "$(dirname -- "$0")" && pwd -P)
mode=${1:-}
shift || true
if [[ $mode != check && $mode != record ]]; then
    echo 'usage: replay.sh check|record [PROGRAM ...]' >&2
    exit 2
fi
if [[ ${B2R_CORPUS_IN_SLOT:-0} == 0 ]]; then
    heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
    exec "$heavy" env B2R_CORPUS_IN_SLOT=1 "$corpus/replay.sh" "$mode" "$@"
fi
if ! time_limit=$(command -v timeout || command -v gtimeout); then
    echo 'corpus replay needs timeout or gtimeout to bound child execution' >&2
    exit 2
fi
seconds=${B2R_CORPUS_CASE_TIMEOUT_SECONDS:-30}
if [[ ! $seconds =~ ^[1-9][0-9]{0,2}$ ]]; then
    echo 'B2R_CORPUS_CASE_TIMEOUT_SECONDS must be an integer from 1 to 999' >&2
    exit 2
fi
binaries=${B2R_CORPUS_BINARIES:-}
if [[ -n $binaries ]]; then
    [[ $mode == check ]] || { echo 'record requires Blood, not candidate executables' >&2; exit 2; }
    binaries=$(cd "$binaries" && pwd -P)
else
    blood=$(command -v blood)
    version=$("$blood" --version)
    [[ $version == 'blood 0.0.28 '* ]] || { echo "wrong Blood: $version" >&2; exit 2; }
fi
work=${B2R_CORPUS_WORK:-${TMPDIR:-/tmp}}
mkdir -p "$work"
work=$(cd "$work" && pwd -P)
scratch=$(mktemp -d "$work/corpus.XXXXXXXX")
cleanup() {
    status=$?
    if [[ $status == 0 ]]; then rm -rf -- "$scratch"
    else printf 'Failed replay retained at %s\n' "$scratch" >&2; fi
}
trap cleanup EXIT
plain_tree() {
    local tree=$1 special
    if [[ ! -d $tree || -L $tree ]]; then
        printf 'not an ordinary directory: %s\n' "$tree" >&2
        return 1
    fi
    special=$(find "$tree" -mindepth 1 ! -type d ! -type f -print -quit) || return 1
    if [[ -n $special ]]; then
        printf 'corpus file oracle does not follow links or read special files: %s\n' "$special" >&2
        return 1
    fi
}
if [[ $# == 0 ]]; then
    set -- "$corpus"/[0-9][0-9]-*
    set -- "${@##*/}"
fi
count=0
executed=0
failed=0
for name in "$@"; do
    [[ $name =~ ^[0-9][0-9]-[a-z0-9-]+$ && -f "$corpus/$name/main.blood" ]] || exit 2
    fixture=$corpus/$name
    if [[ -n $binaries ]]; then
        executable=$binaries/$name
        [[ -f $executable && -x $executable ]] || { echo "missing executable: $executable" >&2; exit 1; }
    else
        build=$scratch/$name/build
        cache=$scratch/$name/cache
        tmp=$scratch/$name/build-tmp
        mkdir -p "$build" "$cache" "$tmp"
        cp "$fixture/"*.blood "$build/"
        if [[ -f $fixture/pixel.c ]]; then cp "$fixture/pixel.c" "$build/"; fi
        executable=$build/tool
        if ! (
            cd "$build" && git init -q &&
                env BLOOD_CACHE_DIR="$cache" TMPDIR="$tmp" \
                    BLOOD_PKG_CACHE="${BLOOD_PKG_CACHE:-$cache/pkgs}" \
                    BLOOD_OBJ_CACHE="${BLOOD_OBJ_CACHE:-$cache/objs}" \
                    "$blood" --db "$build/db" --all-errors build --offline --dev -o "$executable"
        ); then
            printf '%s: build failed\n' "$name" >&2
            failed=$(( failed + 1 ))
            continue
        fi
    fi
    lines=$(wc -l < "$fixture/main.blood")
    if (( lines < 50 || lines > 400 )); then
        echo "$name has $lines source lines" >&2
        failed=$(( failed + 1 ))
        continue
    fi
    count=$(( count + 1 ))
    for case in "$fixture"/cases/*; do
        run=$scratch/$name/${case##*/}
        mkdir -p "$run"/{home,tmp,files}
        if [[ -e $case/in || -L $case/in ]]; then
            plain_tree "$case/in" || exit 1
            cp -R "$case/in/." "$run/files/"
        fi
        args=()
        while IFS= read -r arg; do args+=("$arg"); done < "$case/args"
        code=0
        (
            cd "$run/files"
            "$time_limit" -k 2s "${seconds}s" env -i PATH=/usr/bin:/bin HOME="$run/home" TMPDIR="$run/tmp" LC_ALL=C TZ=UTC BLOOD_THREADS=2 \
                "$executable" ${args[@]+"${args[@]}"} < /dev/null > "$run/stdout" 2> "$run/stderr"
        ) || code=$?
        printf '%s\n' "$code" > "$run/exit"
        if [[ $code == 124 || $code == 137 ]]; then
            echo "$name/${case##*/}: execution timed out or was killed ($code)" >&2
            exit 1
        fi
        if [[ $code -ge 126 ]]; then echo "$name/${case##*/}: executable failed ($code)" >&2; exit 1; fi
        plain_tree "$run/files" || exit 1
        if [[ $mode == record ]]; then
            mkdir -p "$case/expected"
            cp "$run/"{stdout,stderr,exit} "$case/expected/"
            rm -rf -- "$case/expected/files"
            entries=$(find "$run/files" -mindepth 1 -print -quit) || exit 1
            if [[ -n $entries ]]; then cp -R "$run/files" "$case/expected/files"; fi
        else
            for stream in stdout stderr exit; do diff -u "$case/expected/$stream" "$run/$stream" || exit 1; done
            if [[ -e $case/expected/files || -L $case/expected/files ]]; then
                plain_tree "$case/expected/files" || exit 1
                diff -ru "$case/expected/files" "$run/files" || exit 1
            else
                entries=$(find "$run/files" -mindepth 1 -print -quit) || exit 1
                if [[ -n $entries ]]; then
                    printf '%s/%s: unexpected file output (%s)\n' "$name" "${case##*/}" "$entries" >&2
                    exit 1
                fi
            fi
        fi
        printf '%s %s/%s (exit %s)\n' "$mode" "$name" "${case##*/}" "$code"
        executed=$(( executed + 1 ))
    done
done
printf '%s: %s independent programs, %s cases, %s build/size failures\n' "$mode" "$count" "$executed" "$failed"
(( failed == 0 ))
