#!/bin/bash
# get.sh DIR: the pinned release of Grace for this system in DIR/grace, checked against SHA256SUMS. Grace needs clang to build programs.
set -euo pipefail
version=0.2.12
here=$(cd "$(dirname "$0")" && pwd)
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) target=aarch64-apple-darwin ;;
  Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
  Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
  *) echo "$0: no pinned release for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
mkdir -p "$1"
file=grace-v$version-$target.tar.gz
curl -fsSL --retry 3 -o "$1/$file" "https://github.com/egoist/grace/releases/download/v$version/$file"
(cd "$1" && grep " $file\$" "$here/SHA256SUMS" | if command -v sha256sum > /dev/null; then sha256sum -c -; else shasum -a 256 -c -; fi && tar -xzf "$file")
"$1/grace" --version
