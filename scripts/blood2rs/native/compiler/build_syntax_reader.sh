#!/usr/bin/env bash
# Independent real compiler parser entry over pinned source; no semantic query.
# Usage: build_syntax_reader.sh OFFICIAL_BLOOD PINNED_BLOOD_CHECKOUT NEW_OUT
set -euo pipefail
if (( $# != 3 )); then echo 'usage: build_syntax_reader.sh BLOOD PINNED_BLOOD_CHECKOUT NEW_OUT' >&2; exit 2; fi
blood="$(realpath "$1")"; source_dir="$(realpath "$2")"; out="$3"
here="$(cd "$(dirname "$0")" && pwd)"
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
test "$(git -C "$source_dir" rev-parse HEAD)" = "$pin"
if [[ "${BLOOD_SYNTAX_RESUME:-0}" != 1 ]]; then
    mkdir "$out"; out="$(realpath "$out")"
    case "$out" in "$source_dir"|"$source_dir"/*) echo 'output outside original source checkout required' >&2; exit 2;; esac
    mkdir "$out/src"
    # Begin with the actual parser/IR/codec cone. The full compiler source
    # fallback is a different fresh workspace, never a patched running reader.
    case "${BLOOD_SYNTAX_SCOPE:-parser}" in
        parser) parts=(compiler/syntax compiler/ir compiler/codec compiler/def.blood compiler/bind_spec.blood compiler/package.blood);;
        full) parts=(compiler);;
        *) echo 'unknown syntax source scope' >&2;exit 2;;
    esac
    git -C "$source_dir" archive "$pin" std "${parts[@]}" pkg/core pkg/verify pkg/diff pkg/binfmt package.blood LICENSE | tar -x -C "$out/src"
    mkdir -p "$out/src/compiler/drive"
    git -C "$out/src" init -q
    cat > "$out/src/workspace.blood" <<'BLOOD'
Workspace { toolchain: "0.0.28", members: ["std", "compiler", "pkg/core", "pkg/verify", "pkg/diff", "pkg/binfmt"] }
BLOOD
    cat > "$out/src/package.blood" <<'BLOOD'
Package { name: "blood", entry: "blood.drive.native_syntax_main", caps: [.Fs, .Env, .Stdio] }
BLOOD
    cp "$here/native_surface.blood.in" "$out/src/compiler/drive/native_surface.blood"
    cp "$here/../wire.blood" "$out/src/compiler/drive/native_surface_wire.blood"
    cp "$here/native_syntax_entry.blood.in" "$out/src/compiler/drive/native_syntax_entry.blood"
    sha256sum "$blood" "$out/src/compiler/drive/"native_surface*.blood "$out/src/compiler/drive/native_syntax_entry.blood" > "$out/input-sha256.txt"
    printf '%s\n' "$pin" > "$out/compiler-pin.txt"
    printf '%s\n' "${BLOOD_SYNTAX_SCOPE:-parser}" > "$out/source-scope.txt"
    (cd "$out/src"; find . -name '*.blood' -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum) > "$out/staged-source.sha256"
else
    out="$(realpath "$out")"
    test "$(cat "$out/compiler-pin.txt")" = "$pin"
    sha256sum -c --quiet "$out/input-sha256.txt"
    (cd "$out/src"; sha256sum -c --quiet "$out/staged-source.sha256")
    if [[ ! -d "$out/src/.git" ]]; then git -C "$out/src" init -q; fi
fi
if [[ "${BLOOD_SYNTAX_PREPARE_ONLY:-0}" == 1 ]]; then
    printf 'Prepared exact parser sources at %s; build not started.\n' "$out"
    exit 0
fi
export BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=96 BLOOD_CACHE_DIR="$out/cache"
# On the shared Linux experiment host: never start below 5.5GiB available,
# and kill just this independent build group if 3GiB guard is reached.
if [[ -r /proc/meminfo ]]; then
    mem=$(awk '/MemAvailable:/{print $2}' /proc/meminfo)
    if (( mem<5767168 )); then echo "defer syntax build: available $mem KiB" >&2; exit 75; fi
fi
setsid bash -c 'set -e
ulimit -v 1572864
cd "$1/src"
"$2" --db "$1/db" build --offline --dev blood.drive.native_syntax_main -o "$1/blood-syntax"
' native-syntax-build "$out" "$blood" > "$out/build.log" 2>&1 &
pid=$!
while kill -0 "$pid" 2>/dev/null; do
    if [[ -r /proc/meminfo ]]; then
        mem=$(awk '/MemAvailable:/{print $2}' /proc/meminfo)
        if (( mem<3145728 )); then echo "memory guard stopped independent syntax build ($mem KiB)" >&2;kill -- "-$pid" 2>/dev/null || true;wait "$pid" || true;exit 75;fi
    fi
    sleep 1
done
wait "$pid"
sha256sum "$out/blood-syntax" > "$out/binary-sha256.txt"
