#!/usr/bin/env bash
# Scheduler: do not wrap this script in heavy. Each fixture takes its own slot.
set -euo pipefail
if (( $# < 4 )); then
    echo 'usage: schedule.sh surface|bir CONVERTER PINNED_STD_SOURCE NEW_SCRATCH [PROGRAM ...]' >&2
    exit 2
fi
route=$1
binary=$(realpath "$2")
std=$(realpath "$3")
out=$4
shift 4
corpus=$(cd "$(dirname "$0")" && pwd -P)
case $route in
    surface) runner="$corpus/convert.sh" ;;
    bir) runner="$corpus/../bir/corpus.sh" ;;
    *) printf 'unknown converter route: %s\n' "$route" >&2; exit 2 ;;
esac
if (( $# == 0 )); then
    set -- "$corpus"/[0-9][0-9]-*
    set -- "${@##*/}"
fi
seen=' '
for name in "$@"; do
    [[ $name =~ ^[0-9][0-9]-[a-z0-9-]+$ && -f $corpus/$name/package.blood ]] || {
        printf 'unknown corpus program: %s\n' "$name" >&2
        exit 2
    }
    if [[ $seen == *" $name "* ]]; then
        printf 'repeated corpus program: %s\n' "$name" >&2
        exit 2
    fi
    seen+="$name "
done
mkdir "$out"
out=$(realpath "$out")
heavy=${B2R_HEAVY:-$HOME/.cache/b2r/bin/heavy}
passed=0
conversion_failed=0
comparison_failed=0
printf 'program\tresult\texit\tlog\n' > "$out/results.tsv"
for name in "$@"; do
    code=0
    log="$out/$name.log"
    "$heavy" "$runner" "$binary" "$std" "$out/$name" "$name" > "$log" 2>&1 || code=$?
    if (( code == 0 )); then
        result=pass
        passed=$((passed + 1))
    elif [[ -f $out/$name/$name/replay.log ]]; then
        result=comparison-failed
        comparison_failed=$((comparison_failed + 1))
    else
        result=conversion-failed
        conversion_failed=$((conversion_failed + 1))
    fi
    printf '%s\t%s\t%s\t%s\n' "$name" "$result" "$code" "$log" | tee -a "$out/results.tsv"
done
printf '%s: %s passed, %s conversion/build failures, %s comparison failures\n' \
    "$route" "$passed" "$conversion_failed" "$comparison_failed"
(( conversion_failed == 0 && comparison_failed == 0 ))
