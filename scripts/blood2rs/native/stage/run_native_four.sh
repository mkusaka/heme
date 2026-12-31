#!/usr/bin/env bash
# Conversion-only runner. Requires no Python, cargo, rustc or app execution.
# Optional BASELINE compares existing Cargo-tested Rust bytes with cmp.
set -euo pipefail
umask 077
usage() { printf '%s\n' 'usage: run-native-four.sh NEW_ABSOLUTE_OUT HEME_V24 SOURCE_SWITCHBLADE BLOOD_SOURCE BLOOD_EXE GIT_EXE V25_SYNTAX V23_SEMANTIC V24_EMITTER STAGE_TRANSLATE STAGE_SHA256 [spring|matcher|color|calc ...]' >&2; exit 2; }
(( $# >= 11 )) || usage
out=$1; heme=$2; repo=$3; blood_repo=$4; compiler=$5; git=$6; syntax=$7; semantic=$8; emitter=$9; stage=${10}; stage_sha=${11}
shift 11
if (( $# == 0 )); then set -- spring matcher color calc; fi
for p in "$out" "$heme" "$repo" "$blood_repo" "$compiler" "$git" "$syntax" "$semantic" "$emitter" "$stage"; do [[ "$p" == /* && "$p" != / ]] || usage; done
[[ ! -e "$out" && ! -L "$out" ]] || { echo "output must be new" >&2; exit 2; }
# Reject before creating even a directory in a trusted checkout or tools.
[[ $(realpath -m -- "$out") == "$out" ]] || { echo "output must be a canonical absolute path" >&2; exit 2; }
for p in "$heme" "$repo" "$blood_repo" "$compiler" "$git" "$syntax" "$semantic" "$emitter" "$stage"; do
  [[ $(realpath -e -- "$p") == "$p" ]] || { echo "noncanonical or missing pinned input: $p" >&2; exit 2; }
done
for p in "$heme" "$repo" "$blood_repo" "$(dirname "$compiler")" "$(dirname "$git")" "$(dirname "$syntax")" "$(dirname "$semantic")" "$(dirname "$emitter")" "$(dirname "$stage")"; do
  [[ "$out" != "$p" && "$out" != "$p/"* ]] || { echo "output must be outside all pinned inputs" >&2; exit 2; }
done
[[ "$stage_sha" =~ ^[0-9a-f]{64}$ ]] || usage
# Linux x86_64, official toolchain and frozen producer identities.
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || { echo 'This verified recipe targets Linux x86_64 only' >&2; exit 2; }
sha(){ sha256sum "$1" | cut -d ' ' -f1; }
pin(){ [[ $(sha "$1") == "$2" ]] || { printf 'digest mismatch: %s\n' "$1" >&2; exit 2; }; }
compiler_sha=988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10
syntax_sha=1b0fdbadfd5d7609b09896324fa0a17b4026282a45557c452ad0799dca9b69ab
semantic_sha=5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da
emitter_sha=0e55192ca4f7d49860aa1efb52ba1eb6ab9384a3deccf19a8e77232bbd791bcb
patch="$heme/scripts/blood2rs/experimental/compiler-facts/compiler-v2.3-value.patch"
patch_sha=ef00861d9ff04fbd8d1a5fa7756e533d910eeffb7882779f3766e93142288d4d
pin "$compiler" "$compiler_sha"; pin "$syntax" "$syntax_sha"; pin "$semantic" "$semantic_sha"; pin "$emitter" "$emitter_sha"; pin "$patch" "$patch_sha"; pin "$stage" "$stage_sha"
git_sha=$(sha "$git")
[[ "$git_sha" == 97544cf49c1d8cd7e4963e396bea2b7a54c408992c7afbea6ecee013fe51a755 || "$git_sha" == 356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60 ]] || { echo 'Git binary is not an experimentally verified digest' >&2; exit 2; }
# Git root identities are rechecked inside the native process, too.
[[ $("$git" --no-replace-objects --no-pager -C "$repo" rev-parse --verify HEAD) == 2398cb866bc79787ecbebb255540b96c3591e1c4 ]] || exit 2
[[ $("$git" --no-replace-objects --no-pager -C "$blood_repo" rev-parse --verify HEAD) == c3b7430d145ebedb7248e0b92a86780d14c8c211 ]] || exit 2
for target in "$@";do case "$target" in spring|matcher|color|calc) ;; *) usage;; esac; done
mkdir -- "$out"
mkdir -- "$out/home"
printf 'conversion_script_sha256=%s\nstage_sha256=%s\ngit_sha256=%s\n' "$(sha "$0")" "$stage_sha" "$git_sha" > "$out/pins.txt"
as_kib=${AS_KIB:-4194304}; mem_kib=${MEM_GUARD_KIB:-4194304}; disk_kib=${DISK_GUARD_KIB:-4718592}
[[ "$as_kib" =~ ^[0-9]+$ && "$mem_kib" =~ ^[0-9]+$ && "$disk_kib" =~ ^[0-9]+$ ]] || usage
child=
stop_group(){ if [[ -n "$child" ]] && kill -0 "$child" 2>/dev/null; then kill -TERM -- "-$child" 2>/dev/null || true; sleep 1; kill -KILL -- "-$child" 2>/dev/null || true; fi; }
trap 'stop_group; exit 130' INT TERM
for target in "$@"; do
  target_name="switchblade-$target"
  spec="$heme/scripts/blood2rs/targets/$target_name.json"
  [[ ! -e "$out/$target_name" ]] || exit 2
  started=$(date -u +%FT%TZ)
  printf '%s %s begin\n' "$started" "$target_name"
  # Shell-only process-group guard; no interpreter is invoked for staging,
  # native reader, projection, allocation validation or Rust emission.
  (
    ulimit -v "$as_kib"
    exec setsid env -i PATH=/usr/bin:/bin LC_ALL=C HOME="$out/home" "$stage" --translate \
      "$spec" "$(sha "$spec")" "$repo" "$git" "$git_sha" "$compiler" "$compiler_sha" \
      "$blood_repo" "$syntax" "$syntax_sha" "$semantic" "$semantic_sha" \
      "$patch" "$patch_sha" "$emitter" "$emitter_sha" "$out/$target_name"
  ) >"$out/$target_name.log" 2>&1 &
  child=$!
  guard_failed=0
  while kill -0 "$child" 2>/dev/null; do
    avail=$(awk '/^MemAvailable:/ {print $2; exit}' /proc/meminfo)
    disk=$(df -Pk "$out" | awk 'NR == 2 {print $4}')
    printf '%s mem=%s disk=%s\n' "$(date -u +%FT%TZ)" "$avail" "$disk" >> "$out/$target_name.progress"
    if (( avail < mem_kib || disk < disk_kib )); then
      printf 'RESOURCE STOP mem=%s disk=%s\n' "$avail" "$disk" >> "$out/$target_name.log"
      stop_group; guard_failed=1; break
    fi
    sleep 3
  done
  set +e; wait "$child"; status=$?; set -e; child=
  if (( guard_failed ));then status=99;fi
  printf '%s\n' "$status" > "$out/$target_name.exit"
  (( status == 0 )) || { cat "$out/$target_name.log" >&2; exit "$status"; }
  [[ -f "$out/$target_name/receipt.json" && -f "$out/$target_name/generated.rs" ]] || exit 2
  gen_sha=$(sha "$out/$target_name/generated.rs")
  printf '%s %s %s\n' "$(date -u +%FT%TZ)" "$target_name" "$gen_sha" >> "$out/generated.sha256"
  if [[ -n ${BASELINE:-} ]]; then
    # Independent comparator, not an input to generation.
    cmp "$out/$target_name/generated.rs" "$BASELINE/$target_name/verified/crate/src/lib.rs"
    printf '%s byte-identical-to-v24-Cargo-tested-output %s\n' "$target_name" "$gen_sha" >> "$out/parity.tsv"
  fi
  printf '%s %s generated Rust %s (conversion only)\n' "$(date -u +%FT%TZ)" "$target_name" "$gen_sha"
done
