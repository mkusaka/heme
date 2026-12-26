#!/bin/sh
# Builds the pinned Blood tools used as the conformance oracle and benchmark baseline.
#
#   scripts/build-blood.sh DIR [BINARY...]
#
# Binaries are written to DIR/bin. Without BINARY, all tools in conformance/upstream.toml are
# built. BINARY is a Heme name such as hwc. Nothing is written outside DIR.
set -eu

[ $# -ge 1 ] || { echo "usage: $0 DIR [BINARY...]" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$1"
dir=$(cd "$1" && pwd)
shift

upstream=$root/conformance/upstream.toml
top() { sed -n "s/^$1 = \"\\(.*\\)\"/\\1/p" "$upstream" | head -1; }
repo=$(top repository)
tag=$(top tag)
commit=$(top commit)

# Binary names contain no spaces, so splitting is intended.
# shellcheck disable=SC2046
[ $# -gt 0 ] || set -- $(sed -n 's/^binary = "\(.*\)"/\1/p' "$upstream")

# Prints "BLOOD SOURCE" for the [[tool]] table of a Heme binary.
lookup() {
  awk -F'"' -v want="$1" '
    /^blood = / { blood = $2 } /^binary = / { binary = $2 }
    /^source = / && binary == want { print blood, $2 }' "$upstream"
}
missing=
for binary in "$@"; do
  entry=$(lookup "$binary")
  [ -n "$entry" ] || { echo "$0: unknown binary $binary" >&2; exit 2; }
  [ -x "$dir/bin/${entry%% *}" ] || missing=1
done
[ -n "$missing" ] || exit 0

# Checksums come from SHA256SUMS.txt of the pinned release. Update them together with the tag.
[ "$tag" = v0.0.23 ] || { echo "$0: no toolchain checksums for $tag" >&2; exit 1; }
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) host=linux-x86_64 sum=22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a ;;
  Linux-aarch64) host=linux-arm64 sum=d91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e ;;
  Darwin-arm64) host=macos-arm64 sum=f211878a859e2c230a952092a10b07979783afc18d68ab321f4ea927c3e34355 ;;
  *) echo "$0: unsupported host $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

if [ ! -x "$dir/toolchain/blood" ]; then
  archive=$dir/blood.tar.gz
  curl -fsSL --retry 3 -o "$archive" "$repo/releases/download/$tag/blood-${tag#v}-$host.tar.gz"
  [ "$(sha256 "$archive")" = "$sum" ] || { echo "$0: checksum mismatch for $archive" >&2; exit 1; }
  rm -rf "$dir/toolchain.tmp"
  mkdir "$dir/toolchain.tmp"
  tar -xzf "$archive" -C "$dir/toolchain.tmp"
  mv "$dir/toolchain.tmp" "$dir/toolchain"
  rm "$archive"
fi
[ -d "$dir/src/.git" ] || git -c advice.detachedHead=false clone -q --depth 1 -b "$tag" "$repo" "$dir/src"
actual=$(git -C "$dir/src" rev-parse HEAD)
[ "$actual" = "$commit" ] || { echo "$0: $tag is $actual, expected $commit" >&2; exit 1; }

mkdir -p "$dir/bin"
export BLOOD_CACHE_DIR="$dir/cache" BLOOD_TOOLCHAIN=local BLOOD_TOOLCHAIN_AUTO=0
cd "$dir/src"
for binary in "$@"; do
  entry=$(lookup "$binary")
  blood=${entry%% *}
  source=${entry#* }
  if [ -x "$dir/bin/$blood" ]; then continue; fi
  main=$(sed -n 's/.*entry: *"\([^"]*\)".*/\1/p' "$source/package.blood" | head -1)
  "$dir/toolchain/blood" build "$main" -o "$dir/bin/$blood"
done
