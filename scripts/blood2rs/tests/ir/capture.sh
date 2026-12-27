#!/bin/sh
# capture.sh NAME TARGET..: builds and runs the tests of a package and keeps the LLVM IR of everything they reach in cap/NAME.
T=$(cd "$(dirname "$0")" && pwd); N=$1; shift; at() { python3 "$T/../../paths.py" "$1"; }; W=$(at work)/ir; mkdir -p "$W"
rm -rf "$T/cap/$N" "$T/cap/$N.log" "$W/cache-$N"; cd "$(at sources)"
KEEP_LL=$T/cap/$N PATH=$T/bin:$PATH BLOOD_TEST_CC=clang BLOOD_DEV_CC=clang BLOOD_DEV_BACKEND=llvm BLOOD_NO_VERDICT_CACHE=1 BLOOD_CACHE_DIR=$W/cache-$N BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0 \
  "$(at toolchain)" test "$@" --dev 2>&1 | tail -5
rm -rf "$W/cache-$N"; du -sh "$T/cap/$N"
