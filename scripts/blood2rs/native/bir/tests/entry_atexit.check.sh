#!/usr/bin/env bash
# Run after the native/Rust pair has matched both streams and the exit status.
test "$rs_rc" = 19
printf 'MX' | diff -u - rs.out
test ! -s rs.err
