#!/usr/bin/env bash
# Exact reviewed origin-proof producer candidate; no analyzed app build or execution.
# Explicit opt-in is required after checking build resources.
# Portable inputs supplied by caller; see docs. No remote operations.
set -euo pipefail
# Do not allow a caller's Python optimizer to remove validation checks.
unset PYTHONOPTIMIZE
phase=${1:?plan|prepare|load|check|build}
case "$phase" in plan|prepare|load|check|build) ;; *) exit 2;; esac
: "${B2R_BASE:?exact reviewed candidate source base}"
: "${B2R_MANIFEST:?reviewed candidate source-manifest.json}"
: "${B2R_PATCH:?reviewed candidate full patch}"
: "${B2R_MANIFEST_SHA:?reviewed exact source manifest SHA256}"
: "${B2R_PATCH_SHA:?reviewed exact full patch SHA256}"
: "${B2R_SOURCE_COUNT:?reviewed exact source file count}"
: "${B2R_OUT:?fresh candidate output root}"
: "${B2R_STOCK_BLOOD:?official pinned compiler binary absolute path}"
: "${B2R_LLVM:?reviewed libLLVM.so.19.1 absolute path}"
: "${CC:?explicit pinned clang driver path}"
for p in "$B2R_BASE" "$B2R_MANIFEST" "$B2R_PATCH" "$B2R_OUT" "$B2R_STOCK_BLOOD" "$B2R_LLVM" "$CC";do
 case "$p" in /*) ;; *) exit 2;;esac
done
# All inputs and the output parent must be canonical local paths. Never
# populate a directory under the base, a tool input, or a Git working tree.
python3 -B - "$B2R_OUT" "$B2R_BASE" "$B2R_MANIFEST" "$B2R_PATCH" "$B2R_STOCK_BLOOD" "$B2R_LLVM" "$CC" <<'PATHS'
from pathlib import Path
import sys,stat,subprocess,os
out=Path(sys.argv[1]); inputs=[Path(x) for x in sys.argv[2:]]
def need(ok,why):
    if not ok: raise ValueError(why)
need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and
     out.resolve()==out and not out.is_symlink(), "noncanonical output")
for i,p in enumerate(inputs):
    need(p.resolve(strict=True)==p and not p.is_symlink() and
         (p.is_dir() if i==0 else stat.S_ISREG(p.lstat().st_mode)), "noncanonical input")
    need(not out.is_relative_to(p) and not p.is_relative_to(out), "output overlaps input")
env={k:v for k,v in os.environ.items() if not k.startswith("GIT_")}
env.update(LC_ALL="C",GIT_CONFIG_GLOBAL="/dev/null",GIT_CONFIG_NOSYSTEM="1",GIT_OPTIONAL_LOCKS="0")
x=subprocess.run(["git","-C",str(out.parent),"rev-parse","--show-toplevel"],env=env,capture_output=True)
need(x.returncode!=0 and b"not a git repository" in x.stderr,"output must be outside Git worktrees")
PATHS
[[ "$B2R_MANIFEST_SHA" =~ ^[0-9a-f]{64}$ && "$B2R_PATCH_SHA" =~ ^[0-9a-f]{64}$ && "$B2R_SOURCE_COUNT" =~ ^[0-9]+$ ]]
test "$B2R_SOURCE_COUNT" -ge 3214 && test "$B2R_SOURCE_COUNT" -le 3300
test "$(sha256sum "$B2R_MANIFEST"|cut -d' ' -f1)" = "$B2R_MANIFEST_SHA"
test "$(sha256sum "$B2R_PATCH"|cut -d' ' -f1)" = "$B2R_PATCH_SHA"
test "$(sha256sum "$B2R_STOCK_BLOOD"|cut -d' ' -f1)" = 988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10
test "$(sha256sum "$B2R_LLVM"|cut -d' ' -f1)" = 3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a
test "$(sha256sum "$CC"|cut -d' ' -f1)" = 0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a
verify_src() {
  python3 -B - "$B2R_MANIFEST" "$1" "${2:-0}" "$B2R_PATCH_SHA" "$B2R_SOURCE_COUNT" <<'PY'
import hashlib,json,sys,stat
from pathlib import Path
m=json.loads(Path(sys.argv[1]).read_bytes());d=Path(sys.argv[2]);allow_git=sys.argv[3]=="1"
def need(ok,why):
    if not ok: raise ValueError(why)
actual={}
for p in d.rglob('*'):
    rel=p.relative_to(d)
    if p.is_symlink():raise ValueError('symlink: '+str(p))
    mode=p.lstat().st_mode
    need(stat.S_ISREG(mode) or stat.S_ISDIR(mode),"nonregular source entry: "+str(p))
    if rel.parts and rel.parts[0]=='.git':
        need(allow_git,"unexpected .git in base")
        # Only the independently initialized local repository metadata is excluded;
        # neither symlinks nor nonregular filesystem entries may hide inside it.
        if not (p.is_file() or p.is_dir()):raise ValueError('unexpected .git entry')
        continue
    if stat.S_ISREG(mode):
        actual[rel.as_posix()]=hashlib.sha256(p.read_bytes()).hexdigest()
need(m['compiler_sha']=='c3b7430d145ebedb7248e0b92a86780d14c8c211',"compiler source pin")
need(m['patch_sha256']==sys.argv[4],"patch identity")
need(len(actual)==int(sys.argv[5]) and actual==m['files'],"compiler preimage drift")
print('Verified exact',len(actual),'candidate source member hashes')
PY
}
# Default: only explicit optimization knobs; symbols separate experiment because they alter
# debug metadata, linker build ID, binary size, and startup identity hashing.
symbols=()
case "${B2R_SYMBOLS:-0}" in 0) ;; 1) symbols=(--symbols);; *) exit 2;; esac
build=("$B2R_STOCK_BLOOD" build --dev --opt 2 --lto off --pgo off --offline "${symbols[@]}" --db "$B2R_OUT/db" blood.drive.facts_main -o "$B2R_OUT/blood-facts-origin-proof-o2")
if test "$phase" = plan;then
  verify_src "$B2R_BASE"
  printf 'Source and patch hashes pinned; no build launched.\n'
  printf '%q ' "${build[@]}";printf '\n'
  "$B2R_STOCK_BLOOD" --version
  "$CC" --version | head -1
  exit 0
fi
test "${B2R_APPROVED_BUILD:-}" = exact-origin-proof-o2
# Never share query store, output, HOME, package cache or cache with a previous producer.
if test "$phase" = prepare;then
  test ! -e "$B2R_OUT"
  verify_src "$B2R_BASE"
  mkdir -- "$B2R_OUT"
  mkdir -- "$B2R_OUT/home" "$B2R_OUT/cache" "$B2R_OUT/tmp" "$B2R_OUT/pkgs"
  cp -a -- "$B2R_BASE" "$B2R_OUT/src"
  # Blood guards caches against the nearest enclosing Git worktree (including a
  # parent /workspace marker). This is a new isolated source checkout, not a
  # worktree of any repository. Give it its own local empty root, no remotes/hooks.
  test ! -e "$B2R_OUT/src/.git"
  GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 git init --quiet --template= "$B2R_OUT/src"
  verify_src "$B2R_OUT/src" 1
  test "$(git -C "$B2R_OUT/src" rev-parse --show-toplevel)" = "$(realpath "$B2R_OUT/src")"
  test -z "$(git -C "$B2R_OUT/src" remote)"
  printf '%s
' 'local empty Git root only; no remotes/commits, source hash verified' >"$B2R_OUT/source-boundary.txt"
  cp -- "$B2R_MANIFEST" "$B2R_OUT/source-manifest.json"
  cp -- "$B2R_PATCH" "$B2R_OUT/candidate-full.patch"
  sha256sum "$B2R_STOCK_BLOOD" "$CC" "$B2R_LLVM" >"$B2R_OUT/tools.sha256"
  printf '%q ' "${build[@]}" >"$B2R_OUT/build-planned.command";printf '\n' >>"$B2R_OUT/build-planned.command"
  exit 0
fi
test -d "$B2R_OUT/src/.git"
test ! -L "$B2R_OUT/src/.git"
test "$(git -C "$B2R_OUT/src" rev-parse --show-toplevel)" = "$(realpath "$B2R_OUT/src")"
test -z "$(git -C "$B2R_OUT/src" remote)"
python3 -B - "$B2R_OUT" <<'BOUNDARY'
from pathlib import Path
import sys
r=Path(sys.argv[1]).resolve();src=r/'src'
for n in ('home','cache','pkgs','tmp','db'):
    p=r/n
    if p.is_symlink() or p.resolve().is_relative_to(src): raise ValueError("unsafe cache path: "+n)
BOUNDARY
test ! -e "$B2R_OUT/$phase.exit";test ! -e "$B2R_OUT/$phase.command"
test "$(sha256sum "$B2R_OUT/source-manifest.json"|cut -d' ' -f1)" = "$(sha256sum "$B2R_MANIFEST"|cut -d' ' -f1)"
test "$(sha256sum "$B2R_OUT/candidate-full.patch"|cut -d' ' -f1)" = "$(sha256sum "$B2R_PATCH"|cut -d' ' -f1)"
sha256sum -c "$B2R_OUT/tools.sha256"
test "$(cat "$B2R_OUT/build-planned.command")" = "$(printf '%q ' "${build[@]}")"
verify_src "$B2R_OUT/src" 1
export HOME="$B2R_OUT/home" BLOOD_STD_STORE=0 BLOOD_CACHE_DIR="$B2R_OUT/cache" BLOOD_PKG_CACHE="$B2R_OUT/pkgs" TMPDIR="$B2R_OUT/tmp"
export BLOOD_OFFLINE=1 BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0 BLOOD_JOBS=1 BLOOD_THREADS=1 BLOOD_QUERY_CACHE_MB=256
export BLOOD_DEV_BACKEND=llvm BLOOD_DEV_CC=libllvm BLOOD_LIBLLVM="$B2R_LLVM" BLOOD_LIBLLVM_TRACE=1
export GIT_ALLOW_PROTOCOL=file GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0 GIT_NO_LAZY_FETCH=1
unset BLOOD_VERIFY BLOOD_DEV_STANDALONE BLOOD_PGO_USE BLOOD_PGO_GENERATE BLOOD_LTO BLOOD_NO_LTO
# Previous O0 selfbuild took 19m47s with 6.6GB address limit; O2 may cost more.
# These are bounds, not a prediction. Do not automatically retry a stopped run.
start_ram_kib=$((8*1024*1024)); start_disk_kib=$((8*1024*1024))
stop_ram_kib=$((3328*1024)); stop_disk_kib=$((4096*1024))
test "$(awk '/MemAvailable:/{print $2}' /proc/meminfo)" -ge "$start_ram_kib"
test "$(df -Pk "$B2R_OUT"|awk 'END{print $4}')" -ge "$start_disk_kib"
if test "$phase" = check;then test "$(cat "$B2R_OUT/load.exit")" = 0 && test -z "$(cat "$B2R_OUT/load.guard")";fi
if test "$phase" = build;then test "$(cat "$B2R_OUT/check.exit")" = 0 && test -z "$(cat "$B2R_OUT/check.guard")";fi
case "$phase" in
 load) cmd=("$B2R_STOCK_BLOOD" load --stage-only --db "$B2R_OUT/db" .);;
 check) cmd=("$B2R_STOCK_BLOOD" check --offline --json --all-errors --db "$B2R_OUT/db" blood.drive.facts_main);;
 build) cmd=("${build[@]}");;
esac
printf '%q ' "${cmd[@]}" >"$B2R_OUT/$phase.command";printf '\n' >>"$B2R_OUT/$phase.command"
printf '%s\n' "JOBS=1 THREADS=1 QUERY_CACHE_MB=256 DEV_BACKEND=llvm DEV_CC=libllvm OPT=2 LTO=off PGO=off SYMBOLS=${B2R_SYMBOLS:-0}" >"$B2R_OUT/$phase.knobs"
cd "$B2R_OUT/src"
ulimit -v 6600000
set +e
setsid "${cmd[@]}" >"$B2R_OUT/$phase.log" 2>"$B2R_OUT/$phase.stderr" & pid=$!
beg=$SECONDS; guard=""
stop_group() {
  kill -TERM -- "-$pid" 2>/dev/null || true
  sleep 2
  kill -KILL -- "-$pid" 2>/dev/null || true
}
on_interrupt() {
  guard=interrupted
  echo "GUARD $guard" >>"$B2R_OUT/$phase.progress"
  stop_group
}
trap on_interrupt INT TERM HUP
while kill -0 "$pid" 2>/dev/null;do
 if test -n "$guard"; then break; fi
 ram=$(awk '/MemAvailable:/{print $2}' /proc/meminfo);disk=$(df -Pk "$B2R_OUT"|awk 'END{print $4}')
 { date -u;ps -o pid,ppid,etime,time,rss,vsz,%cpu,stat,comm -p "$pid" --ppid "$pid"
   printf 'MemAvailableKiB %s DiskFreeKiB %s\n' "$ram" "$disk";printf 'object count ';find "$B2R_OUT/cache" -type f -name '*.o' | wc -l; } >>"$B2R_OUT/$phase.progress"
 if test "$ram" -lt "$stop_ram_kib";then guard=memory;elif test "$disk" -lt "$stop_disk_kib";then guard=disk;elif test "$((SECONDS-beg))" -gt 5400;then guard=time;fi
 if test -n "$guard";then
   echo "GUARD $guard" >>"$B2R_OUT/$phase.progress"
   stop_group;break
 fi
 sleep 2
done
wait "$pid";rc=$?
trap - INT TERM HUP
set -e
printf '%s\n' "$rc" >"$B2R_OUT/$phase.exit"
printf '%s\n' "$guard" >"$B2R_OUT/$phase.guard"
verify_src "$B2R_OUT/src" 1
if test "$phase" = build && test "$rc" = 0 && test -z "$guard";then
 test -x "$B2R_OUT/blood-facts-origin-proof-o2"
 sha256sum "$B2R_OUT/blood-facts-origin-proof-o2" "$B2R_OUT/candidate-full.patch" >"$B2R_OUT/build-sha256.txt"
 # Actual libLLVM tile count/opt-level evidence: refuse a silently unoptimized build.
 python3 -B - "$B2R_OUT/build.stderr" <<'PY'
import re,sys
s=open(sys.argv[1]).read()
rows=re.findall(r'libllvm trace: (\d+) tiles[^\n]*-O0 (\d+), -O1 (\d+), -O2 (\d+), -O3 (\d+), -Ocold (\d+)',s)
if not rows: raise ValueError("no actual libLLVM optimization trace")
# Some compiler runtime/cold units may intentionally get a distinct opt level.
if sum(int(r[3]) for r in rows)<=0: raise ValueError('no actual O2 tiles')
print(rows)
PY
fi
if test -n "$guard"; then exit 1; fi
exit "$rc"
