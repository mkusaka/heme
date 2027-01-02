#!/usr/bin/env bash
# An uncaught Blood failure uses _exit, so the registered callback must not run.
test "$rs_rc" = 1
printf 'M' | diff -u - rs.out
printf 'blood failure: probe.Rejected\n' | diff -u - rs.err
