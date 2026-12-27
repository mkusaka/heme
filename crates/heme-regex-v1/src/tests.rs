//! The tests of `pkg/regex`, translated file by file.

// The translation keeps the shape of Blood's tests, so style lints on them say nothing useful.
#![allow(clippy::style, clippy::complexity, clippy::perf, clippy::suspicious)]
#![allow(clippy::invisible_characters, non_snake_case, unreachable_code)]
#![allow(
    unused_parens,
    unused_variables,
    unused_imports,
    unused_assignments,
    unused_mut,
    dead_code
)]
mod aho;
mod compile_options;
mod fast_lit;
mod l2_regex_fast;
mod parse_bounds;
mod pike_perf;
mod posix_dialect;
mod regex;
mod regex_literal;
mod regex_offset_sink;
mod regex_pcre;
mod regex_pike;
mod regex_prefilter;
mod regex_run;
mod regex_teddy;
mod support;
mod ucd_scripts;
mod unicode16_props;
mod v014_parity;
mod v015_regex_parity;
mod v016_bytes;
mod v016_pcre_regex;
mod v017_issue250;
mod v018_regex_fix;

use aho::*;
use compile_options::*;
use fast_lit::*;
use l2_regex_fast::*;
use parse_bounds::*;
use pike_perf::*;
use posix_dialect::*;
use regex::*;
use regex_literal::*;
use regex_offset_sink::*;
use regex_pcre::*;
use regex_pike::*;
use regex_prefilter::*;
use regex_run::*;
use regex_teddy::*;
use support::*;
use ucd_scripts::*;
use unicode16_props::*;
use v014_parity::*;
use v015_regex_parity::*;
use v016_bytes::*;
use v016_pcre_regex::*;
use v017_issue250::*;
use v018_regex_fix::*;
