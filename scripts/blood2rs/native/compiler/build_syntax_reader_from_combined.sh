#!/usr/bin/env bash
# Reconstruct the exact verified v2.1 compiler source and independent test
# syntax entry. A private optional copied cache accelerates native compilation;
# it is never an input to the emitted report's semantic claims.
set -euo pipefail
if (( $#!=4 && $#!=6 )); then
 echo 'usage: build_syntax_reader_from_combined.sh BLOOD PINNED_BLOOD_CHECKOUT VERIFIED_V21_FULL_PATCH NEW_OUT [WARM_CACHE DB_PATH_RELATIVE_TO_CACHE]' >&2;exit 2
fi
binary="$(realpath "$1")";upstream="$(realpath "$2")";patch="$(realpath "$3")";out="$(realpath -m "$4")"
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
here="$(cd "$(dirname "$0")" && pwd)"
[ "$(git -C "$upstream" rev-parse HEAD)" = "$pin" ]
case "$("$binary" --version)" in "blood 0.0.28 "*) ;; *)echo 'expected pinned official Blood 0.0.28' >&2;exit 1;;esac
[ "$(sha256sum "$patch"|cut -d' ' -f1)" = af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56 ]
case "$out" in "$upstream"|"$upstream"/*)echo 'output must be outside original source' >&2;exit 2;;esac
mkdir "$out";mkdir "$out/src"
git -C "$upstream" archive "$pin" std compiler package.blood pkg/{diff,binfmt,core,verify} | tar -x -C "$out/src"
(cd "$out/src";git init -q;printf '%s\n' 'Workspace { members: ["std", "compiler", "pkg/**"] }' >workspace.blood;git apply --check "$patch";git apply "$patch")
(cd "$out/src";git apply --check "$here/budget-wire-extension.patch";git apply "$here/budget-wire-extension.patch")
cp "$here/native_surface.blood.in" "$out/src/compiler/drive/native_surface.blood"
cp "$here/native_syntax_entry.blood.in" "$out/src/compiler/drive/native_syntax_entry.blood"
# Use actual v2.1 producer wire plus the small explicit budget-argument
# extension. Do not expose consumer-only file anchor fields in the reader.
(cd "$out/src/compiler/drive";printf '%s\n' 'aef39bd2b9b47551c0fde023b815824deae53811eadd91ecf5654e6b8bb66abd  native_surface.blood' 'cf94109f9c4a3a844687b04755e686eab121754e21d53092886c08d3866dd4ea  native_surface_wire.blood' 'a42f4cc1a03b84d3ce2b749af8f54d94180b0f7158bbc10b5b511bd36f9565e1  native_syntax_entry.blood' |sha256sum -c -)
# Keep the exact verified v23 syntax build as the default. The control
# revision is an explicit reviewed source extension, not an arbitrary patch.
case "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" in
 budget-v23) extension=() ;;
 control-v24|catalog-v25|capability-v26|derive-paths-v27|simd-layout-v28)
  ext="$here/control-surface-extension.patch"
  [ "$(sha256sum "$ext"|cut -d' ' -f1)" = 28045db93edae9cbc61618f9b02cf75305f4cae26aa88a54cf1b4763d0c26612 ]
  (cd "$out/src";git apply --check "$ext";git apply "$ext")
  (cd "$out/src/compiler/drive";printf '%s\n' 'f22ff9f45784740c4eb81a57149c4a4d6796bede004598494f848ba14132dbd9  native_surface.blood' '5fb163c2fd24d7cc137e1e5209e7eda50d2270f2214d30b572020e0cd4a1f7a7  native_surface_wire.blood' |sha256sum -c -)
  extension=("$ext")
  if [[ "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" != control-v24 ]]; then
   catalog="$here/catalog-surface-extension.patch"
   [ "$(sha256sum "$catalog"|cut -d' ' -f1)" = 271e2b58ef500c5ffa6b039a55d4a638ad0519f5f250e3baf455e078696924eb ]
   (cd "$out/src";git apply --check "$catalog";git apply "$catalog")
   (cd "$out/src/compiler/drive";printf '%s\n' '45e1e9cc016df907392106cd98d4172d675f068f6bb921093a0d0d08249192a2  native_surface.blood' '81f967ad292ae9d44d1c522d7409e61be1cf9f1ff10c40bb3006cb90951f57b5  native_surface_wire.blood' |sha256sum -c -)
   extension+=("$catalog")
  fi
  if [[ "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == capability-v26 || "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == derive-paths-v27 || "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == simd-layout-v28 ]]; then
   capability="$here/capability-surface-extension.patch"
   [ "$(sha256sum "$capability"|cut -d' ' -f1)" = 38b554eaa6da7a3efb4464e63a160496588315541dae896dd964ef494244dcab ]
   (cd "$out/src";git apply --check "$capability";git apply "$capability")
   (cd "$out/src/compiler/drive";printf '%s\n' 'b56052d6e0e9d8f763d0222a9301313bf055bae3106b64692e27b11f504c3340  native_surface.blood' '6154302dd826bf5f1e2ac28e4baac27b57c12e690b06813367d1031c9bdb3921  native_surface_wire.blood' |sha256sum -c -)
   extension+=("$capability")
  fi
  if [[ "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == derive-paths-v27 || "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == simd-layout-v28 ]]; then
   derive_paths="$here/derive-path-surface-extension.patch"
   (cd "$out/src";git apply --check "$derive_paths";git apply "$derive_paths")
   extension+=("$derive_paths")
  fi
  if [[ "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" == simd-layout-v28 ]]; then
   simd="$here/simd-surface-extension.patch"
   (cd "$out/src";git apply --check "$simd";git apply "$simd")
   extension+=("$simd")
  fi ;;
 *) echo 'unknown reviewed syntax projection revision' >&2;exit 2 ;;
esac
printf '%s\n' "${BLOOD_SYNTAX_PROJECTION:-budget-v23}" >"$out/projection-revision.txt"
sha256sum "$binary" "$patch" "$here/budget-wire-extension.patch" "${extension[@]}" "$out/src/compiler/drive/"native_surface*.blood "$out/src/compiler/drive/native_syntax_entry.blood" >"$out/input-sha256.txt"
printf '%s\n' "$pin" >"$out/compiler-pin.txt"
(cd "$out/src";find . -path './.git' -prune -o -type f -print0|LC_ALL=C sort -z|xargs -0 sha256sum) >"$out/staged-source.sha256"
if [[ "${BLOOD_SYNTAX_PREPARE_ONLY:-0}" == 1 ]]; then printf 'Prepared exact source only: %s\n' "$out";exit 0;fi
# Do not copy another active mutable build cache. Caller supplies a dormant
# verified build cache, never hardlinks or the active semantic reader DB.
if (( $#==6 )); then
 warm="$(realpath "$5")";dbrel="$6"
 [[ "$dbrel" == v1/ws/* && "$dbrel" != *..* && "$dbrel" != *//* ]]
 [ -d "$warm/$dbrel" ]; [ ! -L "$warm/$dbrel" ]
 [[ "$(realpath "$warm/$dbrel")" == "$warm"/* ]]
 cp --reflink=auto -a "$warm" "$out/cache"
 db="$out/cache/$dbrel"
 [[ "$(realpath "$db")" == "$out/cache"/* ]]
else
 mkdir "$out/cache";db="$out/db"
fi
export BLOOD_CACHE_DIR="$out/cache" BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=128
if [[ -r /proc/meminfo ]];then
 [[ "$(awk '/MemAvailable:/{print $2}' /proc/meminfo)" -ge 6291456 ]]||{ echo 'defer build under memory guard' >&2;exit 75; }
fi
setsid bash -c 'set -e;ulimit -v "${BLOOD_SYNTAX_AS_KIB:-4194304}";cd "$1/src";"$2" --db "$3" build --offline --dev blood.drive.native_syntax_main -o "$1/blood-syntax"' build-syntax "$out" "$binary" "$db" >"$out/build.log" 2>&1 &
pid=$!
trap 'kill -- "-$pid" 2>/dev/null || true' TERM INT
while kill -0 "$pid" 2>/dev/null;do
 if [[ -r /proc/meminfo ]]&&(( $(awk '/MemAvailable:/{print $2}' /proc/meminfo)<3145728 ));then kill -- "-$pid"||true;wait "$pid"||true;echo 'defer build under memory guard' >&2;exit 75;fi
 if (( $(df -Pk "$out"|awk 'NR==2{print $4}')<3670016 ));then kill -- "-$pid"||true;wait "$pid"||true;echo 'defer build under disk guard' >&2;exit 75;fi
 sleep 1
done
wait "$pid"
sha256sum "$out/blood-syntax" >"$out/binary-sha256.txt"
cat "$out/build.log" "$out/binary-sha256.txt"
