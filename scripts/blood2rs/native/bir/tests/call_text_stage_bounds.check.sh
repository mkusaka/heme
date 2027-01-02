#!/usr/bin/env bash
test "$rs_rc" = 101
grep -F 'index 3 out of bounds for len 3' rs.err
