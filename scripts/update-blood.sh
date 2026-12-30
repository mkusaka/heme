#!/bin/sh
# Resolve paths relative to this checkout, not the caller's current directory.
set -eu
cd "$(dirname "$0")/.."
exec python3 scripts/blood2rs/update.py "$@"
