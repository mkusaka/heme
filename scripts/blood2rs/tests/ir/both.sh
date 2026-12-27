#!/bin/sh
# both.sh FN LINES BLOOD_DIR RUST_DIR: the two sources of a function
grep -rhE "fn ([A-Za-z_0-9.]+\.)?$1\b" -A"$2" "$3" --include='*.blood' --exclude='*_tests.blood' | sed '2,${/^}/q;}'
echo ----; grep -rhE "fn $1\b" -A"$2" "$4" --include='*.rs' | sed '2,${/^}/q;}'; echo ==========
