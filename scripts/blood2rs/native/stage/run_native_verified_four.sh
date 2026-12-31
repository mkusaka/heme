#!/usr/bin/env bash
# Optional verified-four pipeline: actual native conversion, pinned Cargo check
# and paired original/Rust library tests. No Python/JQ; no app/host execution.
set -euo pipefail
umask 077
usage(){ printf '%s\n' 'usage: run_native_verified_four.sh NEW_ABSOLUTE_OUT HEME SOURCE_SWITCHBLADE BLOOD_SOURCE BLOOD_EXE GIT_EXE V25_SYNTAX V23_SEMANTIC V24_EMITTER COMBINED_STAGE STAGE_SHA256 CARGO_EXE RUSTC_EXE CLANG_EXE MOLD_EXE TRUSTED_OFFLINE_CARGO_HOME [spring|matcher|color|calc ...]' >&2; exit 2; }
(( $# >= 16 )) || usage
out=$1; heme=$2; repo=$3; blood_repo=$4; compiler=$5; git=$6; syntax=$7; semantic=$8; emitter=$9
stage=${10}; stage_sha=${11}; cargo=${12}; rustc=${13}; clang=${14}; mold=${15}; cargo_home=${16}
shift 16
if (( $# == 0 )); then set -- spring matcher color calc; fi
seen=:
for scope in "$@"; do
  case "$scope" in spring|matcher|color|calc) ;; *) usage;; esac
  [[ "$seen" != *":$scope:"* ]] || usage
  seen+="$scope:"
done
[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || usage
[[ "$stage_sha" =~ ^[0-9a-f]{64}$ ]] || usage
runner="$heme/scripts/blood2rs/native/stage/run_native_four.sh"
for p in "$out" "$heme" "$repo" "$blood_repo" "$compiler" "$git" "$syntax" "$semantic" "$emitter" "$stage" "$cargo" "$rustc" "$clang" "$mold" "$cargo_home" "$runner"; do
  [[ "$p" == /* && "$p" != / ]] || usage
done
[[ ! -e "$out" && ! -L "$out" && $(realpath -m -- "$out") == "$out" ]] || { echo 'choose a fresh canonical absolute output' >&2; exit 2; }
for p in "$heme" "$repo" "$blood_repo" "$compiler" "$git" "$syntax" "$semantic" "$emitter" "$stage" "$cargo" "$rustc" "$clang" "$mold" "$cargo_home" "$runner"; do
  [[ $(realpath -e -- "$p") == "$p" ]] || { printf 'noncanonical/missing input %s\n' "$p" >&2; exit 2; }
done
for p in "$heme" "$repo" "$blood_repo" "$cargo_home" "$(dirname "$compiler")" "$(dirname "$git")" "$(dirname "$syntax")" "$(dirname "$semantic")" "$(dirname "$emitter")" "$(dirname "$stage")" "$(dirname "$cargo")" "$(dirname "$(dirname "$rustc")")" "$(dirname "$clang")" "$(dirname "$mold")"; do
  [[ "$out" != "$p" && "$out" != "$p/"* ]] || { echo 'output must be outside all pinned inputs' >&2; exit 2; }
done
[[ -d "$cargo_home" && -f "$runner" ]] || usage
sha(){ sha256sum -- "$1" | cut -d ' ' -f1; }
pin(){ [[ $(sha "$1") == "$2" ]] || { printf 'digest mismatch: %s\n' "$1" >&2; exit 2; }; }
compiler_sha=988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10
syntax_sha=1b0fdbadfd5d7609b09896324fa0a17b4026282a45557c452ad0799dca9b69ab
semantic_sha=5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da
emitter_sha=0e55192ca4f7d49860aa1efb52ba1eb6ab9384a3deccf19a8e77232bbd791bcb
cargo_sha=f5feea24962b670205ff7e8d9d465e4a2444f8e5b741beb063d3060d09c40f7f
rustc_sha=4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df
clang_sha=0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a
mold_sha=1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192
patch_sha=ef00861d9ff04fbd8d1a5fa7756e533d910eeffb7882779f3766e93142288d4d
git_sha=$(sha "$git")
[[ "$git_sha" == 97544cf49c1d8cd7e4963e396bea2b7a54c408992c7afbea6ecee013fe51a755 || "$git_sha" == 356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60 ]] || { echo 'Git binary was not in the verified four-scope recipes' >&2; exit 2; }
pin "$compiler" "$compiler_sha"; pin "$syntax" "$syntax_sha"; pin "$semantic" "$semantic_sha"; pin "$emitter" "$emitter_sha"
pin "$cargo" "$cargo_sha"; pin "$rustc" "$rustc_sha"; pin "$clang" "$clang_sha"; pin "$mold" "$mold_sha"; pin "$stage" "$stage_sha"
pin "$heme/scripts/blood2rs/experimental/compiler-facts/compiler-v2.3-value.patch" "$patch_sha"
runner_sha=$(sha "$runner")
as_kib=${AS_KIB:-4194304}; mem_kib=${MEM_GUARD_KIB:-4194304}; disk_kib=${DISK_GUARD_KIB:-4718592}
[[ "$as_kib" =~ ^[0-9]+$ && "$mem_kib" =~ ^[0-9]+$ && "$disk_kib" =~ ^[0-9]+$ ]] || usage
(( as_kib > 0 && mem_kib > 0 && disk_kib > 0 )) || usage
mkdir -- "$out"; mkdir -- "$out/home"
printf 'wrapper_sha256=%s\nconversion_runner_sha256=%s\nstage_sha256=%s\ngit_sha256=%s\ncargo_sha256=%s\nrustc_sha256=%s\nclang_sha256=%s\nmold_sha256=%s\n' \
  "$(sha "$0")" "$runner_sha" "$stage_sha" "$git_sha" "$cargo_sha" "$rustc_sha" "$clang_sha" "$mold_sha" > "$out/pins.txt"
printf 'scope\tdirect_receipt_sha256\tcargo_check_receipt_sha256\tpaired_execution_receipt_sha256\tgenerated_rust_sha256\n' > "$out/verified.tsv"
child=
conversion_child=
stop_group(){ if [[ -n "$child" ]] && kill -0 "$child" 2>/dev/null; then kill -TERM -- "-$child" 2>/dev/null || true; sleep 1; kill -KILL -- "-$child" 2>/dev/null || true; fi; }
stop_all(){
  stop_group
  if [[ -n "$conversion_child" ]] && kill -0 "$conversion_child" 2>/dev/null; then
    # The existing conversion wrapper owns its stage process group. Let
    # its own TERM trap terminate/wait that group rather than orphan it.
    kill -TERM "$conversion_child" 2>/dev/null || true
    wait "$conversion_child" 2>/dev/null || true
  fi
}
trap 'stop_all; exit 130' INT TERM
guard_stage(){
  local label=$1; shift
  local guard_failed=0 avail disk status
  pin "$stage" "$stage_sha"
  (
    ulimit -v "$as_kib"
    exec setsid env -i PATH=/usr/bin:/bin LC_ALL=C HOME="$out/home" "$stage" "$@"
  ) >"$label.stdout" 2>"$label.stderr" &
  child=$!
  while kill -0 "$child" 2>/dev/null; do
    avail=$(awk '/^MemAvailable:/ {print $2; exit}' /proc/meminfo)
    disk=$(df -Pk "$out" | awk 'NR == 2 {print $4}')
    printf '%s mem=%s disk=%s\n' "$(date -u +%FT%TZ)" "$avail" "$disk" >> "$label.progress"
    if (( avail < mem_kib || disk < disk_kib )); then
      printf 'RESOURCE STOP mem=%s disk=%s\n' "$avail" "$disk" >> "$label.progress"
      stop_group; guard_failed=1; break
    fi
    sleep 3
  done
  set +e; wait "$child"; status=$?; set -e; child=
  printf '%s\n' "$status" > "$label.process-exit"
  if (( guard_failed )); then status=99;fi
  printf '%s\n' "$status" > "$label.exit"
  if (( status != 0 )); then cat "$label.stderr" >&2; return "$status";fi
  pin "$stage" "$stage_sha"
}
for scope in "$@"; do
  d="$out/switchblade-$scope"
  mkdir -- "$d"
  pin "$runner" "$runner_sha"
  # The pre-existing runner owns the conversion process-group guard. Keep
  # it unchanged and preserve its original logs as well as this exit.
  AS_KIB="$as_kib" MEM_GUARD_KIB="$mem_kib" DISK_GUARD_KIB="$disk_kib" \
    "$runner" "$d/conversion" "$heme" "$repo" "$blood_repo" "$compiler" "$git" "$syntax" "$semantic" "$emitter" "$stage" "$stage_sha" "$scope" \
    >"$d/conversion.stdout" 2>"$d/conversion.stderr" &
  conversion_child=$!
  set +e; wait "$conversion_child"; status=$?; set -e; conversion_child=
  printf '%s\n' "$status" > "$d/conversion.exit"
  (( status == 0 )) || { cat "$d/conversion.stderr" >&2; exit "$status"; }
  pin "$runner" "$runner_sha"
  direct="$d/conversion/switchblade-$scope"
  [[ -f "$direct/receipt.json" && -f "$direct/generated.rs" ]] || exit 2
  dsha=$(sha "$direct/receipt.json")
  guard_stage "$d/cargo-check" --cargo-check "$direct/receipt.json" "$dsha" "$heme" \
    "$cargo" "$cargo_sha" "$rustc" "$rustc_sha" "$cargo_home" "$d/cargo"
  [[ -f "$d/cargo/receipt.json" ]] || exit 2
  csha=$(sha "$d/cargo/receipt.json")
  guard_stage "$d/paired-tests" --test-paired "$direct/receipt.json" "$dsha" "$d/cargo/receipt.json" "$csha" "$heme" \
    "$git" "$git_sha" "$compiler" "$compiler_sha" "$cargo" "$cargo_sha" "$rustc" "$rustc_sha" "$clang" "$clang_sha" "$mold" "$mold_sha" "$cargo_home" "$d/tests"
  [[ -f "$d/tests/receipt.json" && -f "$d/tests/validation-receipt.json" ]] || exit 2
  pin "$direct/receipt.json" "$dsha"; pin "$d/cargo/receipt.json" "$csha"
  printf '%s\t%s\t%s\t%s\t%s\n' "$scope" "$dsha" "$csha" "$(sha "$d/tests/receipt.json")" "$(sha "$direct/generated.rs")" >> "$out/verified.tsv"
done
