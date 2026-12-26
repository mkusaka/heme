//! Rust port of Blood's `pkg/regex`, file by file. `docs/tools/heme-regex.md` explains how to use it.
//!
//! Offsets, counts and 64-bit masks are all `usize`, where Blood has `u64`.

// Blood walks buffers by index and passes tables as separate arguments. Keeping both makes the port
// comparable line by line with its source.
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]
// Branches with equal results stay apart where Blood explains them apart, and the public types offer
// what Blood's offer.
#![allow(clippy::if_same_then_else, clippy::len_without_is_empty)]
#![allow(clippy::new_without_default, clippy::module_inception)]

// The port keeps Blood's flat namespace: every module sees every item.
mod aho;
mod bytes;
mod engine;
mod fast_lit;
mod find;
mod matcher;
mod parse;
mod pattern;
mod pcre;
mod pike;
mod prefilter;
mod regex;
mod teddy;
mod ucd;

pub use aho::*;
pub use bytes::*;
pub(crate) use engine::*;
pub use fast_lit::*;
pub(crate) use find::*;
pub use heme_simd::{M8x16, M8x32, M8x64, U8x16, U8x32, U8x64};
pub use matcher::*;
pub use parse::*;
pub use pattern::*;
pub use pcre::*;
pub use pike::*;
pub use prefilter::*;
pub use regex::*;
pub use teddy::*;
pub use ucd::*;

const _: () = assert!(usize::BITS == 64, "offsets and masks share one 64-bit type");

#[cfg(test)]
mod tests;
