#!/usr/bin/env bash
test "$rs_rc" = 49
grep -Fl 'rt::crypto_sha512::try_sha512_blocks(' rust/*.rs
