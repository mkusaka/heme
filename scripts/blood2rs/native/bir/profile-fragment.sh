#!/usr/bin/env bash
# Measure rustc on the exact output of inventory.sh ... fragment, without closing it again.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
if (( $# < 3 )); then
    echo 'usage: profile-fragment.sh FRAGMENT_DIR NEW_OUTPUT_DIRECTORY OPT_LEVEL:CGUS ...' >&2
    exit 2
fi
fragment=$(realpath "$1")
out=$2
shift 2
if [[ ! -s $fragment/fragment.rs || ! -s $fragment/librt.rlib ]]; then
    echo 'expected fragment.rs and librt.rlib from inventory.sh fragment' >&2
    exit 2
fi
seen=$'\n'
for setting in "$@"; do
    if [[ ! $setting =~ ^[0123sz]:[1-9][0-9]{0,4}$ || $seen == *$'\n'"$setting"$'\n'* ]]; then
        printf 'invalid or duplicate rustc profile: %s\n' "$setting" >&2
        exit 2
    fi
    seen+="$setting"$'\n'
done
case $(uname -s) in
    Darwin) timer=(/usr/bin/time -lp); units=1;;
    Linux) timer=(/usr/bin/time -f $'real %e\nuser %U\nsys %S\n%M maximum resident set size'); units=1024;;
    *) echo 'fragment profiling requires macOS or Linux time' >&2; exit 2;;
esac
export LC_ALL=C
if command -v sha256sum >/dev/null; then
    hash_cmd=(sha256sum)
elif command -v shasum >/dev/null; then
    hash_cmd=(shasum -a 256)
else
    echo 'fragment profiling needs sha256sum or shasum' >&2; exit 2
fi
fragment_receipt() (
    cd "$fragment"
    shopt -s nullglob
    "${hash_cmd[@]}" ./fragment.rs ./librt.rlib ./fragment.rs.unit_*.rs
)
mkdir "$out"
out=$(realpath "$out")
fragment_receipt > "$out/inputs.sha256"
"${RUSTC:-rustc}" --version --verbose > "$out/rustc-version.txt"
printf 'opt\tcgu\twall_s\tuser_s\tsys_s\tpeak_rss_bytes\tarchive_bytes\n' | tee "$out/timings.tsv"
for setting in "$@"; do
    opt=${setting%:*}
    cgu=${setting#*:}
    label=o$opt-c$cgu
    archive=$out/$label.rlib
    log=$out/$label.log
    if ! bir_step "${timer[@]}" "${RUSTC:-rustc}" --crate-name blood_fragment --crate-type=rlib --edition=2024 \
        -D unsafe-code --extern "rt=$fragment/librt.rlib" -C "opt-level=$opt" -C "codegen-units=$cgu" \
        "$fragment/fragment.rs" -o "$archive" > "$out/$label.stdout" 2> "$log"; then
        printf '%s: rustc failed; see %s\n' "$label" "$log" >&2
        exit 1
    fi
    if [[ ! -f $archive || ! -s $archive ]]; then
        printf '%s: rustc did not publish a nonempty archive: %s\n' "$label" "$archive" >&2
        exit 1
    fi
    fragment_receipt > "$out/$label.inputs.sha256"
    if ! cmp -s "$out/inputs.sha256" "$out/$label.inputs.sha256"; then
        printf '%s: fragment source or runtime changed during rustc; see %s\n' "$label" "$out" >&2
        exit 1
    fi
    metrics=$(awk -v units="$units" '
        /^real [0-9]+(\.[0-9]+)?$/ { wall=$2 }
        /^user [0-9]+(\.[0-9]+)?$/ { user=$2 }
        /^sys [0-9]+(\.[0-9]+)?$/ { sys=$2 }
        /^[[:space:]]*[0-9]+[[:space:]]+maximum resident set size$/ { rss=$1 }
        END {
            if (wall == "" || user == "" || sys == "" || rss == "") exit 1
            printf "%s\t%s\t%s\t%.0f", wall, user, sys, rss * units
        }
    ' "$log") || { printf '%s: incomplete time output in %s\n' "$label" "$log" >&2; exit 1; }
    size=$(wc -c < "$archive" | awk '{print $1}') || exit 1
    if [[ ! $size =~ ^[1-9][0-9]*$ ]]; then
        printf '%s: invalid archive size: %s\n' "$label" "$size" >&2
        exit 1
    fi
    printf '%s\t%s\t%s\t%s\n' "$opt" "$cgu" "$metrics" "$size" | tee -a "$out/timings.tsv"
done
