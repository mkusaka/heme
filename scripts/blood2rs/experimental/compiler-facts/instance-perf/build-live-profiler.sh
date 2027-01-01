#!/usr/bin/env bash
# Linux experiment helper. Only samples an explicitly launched local reader.
set -euo pipefail
test "$#" = 3 || { echo 'usage: build-live-profiler.sh ABS_BLOOD_CHECKOUT ABS_CLANG ABS_NEW_OUT' >&2; exit 2; }
here=$(cd -- "$(dirname -- "$0")" && pwd -P)
blood=$1 cc=$2 out=$3
pin=c3b7430d145ebedb7248e0b92a86780d14c8c211
export GIT_OPTIONAL_LOCKS=0 GIT_NO_LAZY_FETCH=1 GIT_ALLOW_PROTOCOL=file
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
for p in "$blood" "$cc" "$out"; do
  case "$p" in /*) ;; *) echo 'absolute paths required' >&2; exit 2;; esac
done
test "$(git -C "$blood" rev-parse --verify HEAD)" = "$pin"
test -z "$(GIT_OPTIONAL_LOCKS=0 git -C "$blood" status --porcelain=v1 --untracked-files=all)"
test -f "$cc" && test -x "$cc" && test ! -L "$cc"
test ! -e "$out" && test "$(realpath -- "$(dirname -- "$out")")" = "$(dirname -- "$out")"
case "$(realpath -- "$out")/" in "$(realpath -- "$blood")/"*) echo 'output inside Blood checkout' >&2; exit 2;; esac
if git -C "$(dirname -- "$out")" rev-parse --show-toplevel >/dev/null 2>&1; then
  echo "output must be outside a Git working tree" >&2; exit 2
fi
test "$(sha256sum "$here/live-snapshot.patch" | cut -d' ' -f1)" = 3489736f0bbcbd231471defc413e14e6f9282dbf8e33eddb0801ec98dd0da459
umask 077
mkdir -- "$out"
GIT_NO_LAZY_FETCH=1 GIT_ALLOW_PROTOCOL=file git -C "$blood" show "$pin:tools/prof/prof_auto.c" > "$out/prof_auto.upstream.c"
test "$(sha256sum "$out/prof_auto.upstream.c" | cut -d' ' -f1)" = 2f2f80b0048e7fc4dce74d8ba2e467da29dd52c0459d31c6e599000398816bd3
patch --batch --forward --fuzz=0 --output="$out/prof_auto.live.c" "$out/prof_auto.upstream.c" "$here/live-snapshot.patch"
test "$(sha256sum "$out/prof_auto.live.c" | cut -d' ' -f1)" = b5bee0f3708d20aa34320e51960695b4e8ea006f2d058cc3308540d626e772e2
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -shared -fPIC "$out/prof_auto.live.c" -ldl -o "$out/libprof-live.so"
sha256sum "$cc" "$out/prof_auto.upstream.c" "$out/prof_auto.live.c" "$out/libprof-live.so"
test -z "$(GIT_OPTIONAL_LOCKS=0 git -C "$blood" status --porcelain=v1 --untracked-files=all)"
