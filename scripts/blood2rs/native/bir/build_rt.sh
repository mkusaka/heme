#!/usr/bin/env bash
# Build the reviewed BIR runtime, not user- or converter-generated source.
set -euo pipefail
source "$(dirname "$0")/steps.sh"
bir_runtime_rlib "$1"
