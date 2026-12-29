#!/bin/bash
# build.sh GRACE DIR [TOOL...]: builds the ports without checks for overflow in DIR/off, and with them, as Blood and Heme have them, in DIR/on.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); grace=$1; mkdir -p "$2/off" "$2/on"; out=$(cd "$2" && pwd); shift 2
[ $# -gt 0 ] || set -- $(cd "$here" && ls -d h*)
for tool in "$@"; do
  "$grace" build "$here/$tool/src/main.grace" --release -o "$out/off/$tool"
  "$grace" build "$here/$tool/src/main.grace" --release --checked-arith -o "$out/on/$tool"
done
