#!/usr/bin/env bash
test "$rs_rc" = 48
grep -Fl 'rt::crypto_aes_ctr::try_aes_ctr_xor(' rust/*.rs
grep -Fl 'rt::crypto_ghash::try_ghash_blocks(' rust/*.rs
