#!/usr/bin/env bash
test "$rs_rc" = 68
# The original bytes remain borrowed, but the staged Str header has a named home.
grep -F 'let arg_text_1 = rt::Slot::with(rt::Str::from_view(' rust/*.rs
