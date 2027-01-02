#!/usr/bin/env bash
test "$rs_rc" = 44
grep -F 'rt::crypto_sha512::try_sha512_blocks(' rust/*.rs
