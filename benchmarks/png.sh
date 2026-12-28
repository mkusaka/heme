#!/bin/sh
# Turns the charts into PNG, for places that show no SVG. Needs rsvg-convert (librsvg).
#
#   benchmarks/png.sh DIR [CHART...]
#
# CHART is a name in benchmarks/charts, such as overview or hgrep. Without it, all of them.
set -eu
[ $# -ge 1 ] || { echo "usage: $0 DIR [CHART...]" >&2; exit 2; }
charts=$(cd "$(dirname "$0")/charts" && pwd)
mkdir -p "$1"
out=$1
shift
[ $# -gt 0 ] || set -- $(cd "$charts" && ls | sed 's/\.svg$//')
for name in "$@"; do
  rsvg-convert --zoom 2 "$charts/$name.svg" -o "$out/$name.png"
done
