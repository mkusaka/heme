#!/usr/bin/env bash
test "$rs_rc" = 43
grep -F 'rt::crypto_sha256::sha256_blocks(' rust/*.rs
