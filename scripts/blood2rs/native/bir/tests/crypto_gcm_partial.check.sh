#!/usr/bin/env bash
test "$rs_rc" = 53
grep -Fl 'rt::crypto_ghash::try_ghash_blocks(' rust/*.rs
