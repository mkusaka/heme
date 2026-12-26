//! `hgrep`, a recursive searcher with ripgrep's contract: a Rust port of Blood's `apps/bgrep`,
//! file by file. `docs/tools/hgrep.md` maps the files.
//!
//! Offsets, counts and 64-bit masks are all `usize`, where Blood has `u64`.

// Blood walks buffers by index and passes tables as separate arguments. Keeping both makes the port
// comparable line by line with its source.
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]
// Branches with equal results stay apart where Blood explains them apart, a file may share the name
// of its directory, and `try` blocks become closures that are called at once.
#![allow(
    clippy::if_same_then_else,
    clippy::module_inception,
    clippy::redundant_closure_call,
    clippy::len_without_is_empty,
    clippy::large_enum_variant
)]

mod alt;
mod app;
mod args;
mod cli;
mod compress;
mod engine;
mod file;
mod fragments;
mod os;
mod output;
mod path;
mod pattern;
mod prefilter;
mod readmap;
mod search;
mod std_misc;
mod sync;
mod sys;
mod tasks;
mod walk;
mod walker;

/// Blood's rules for large blocks. Tests count allocations with an allocator of their own.
#[cfg(not(test))]
#[global_allocator]
static HEAP: heme_alloc::Heap = heme_alloc::Heap;

// The port keeps Blood's flat namespace: every module sees every item.
pub use alt::*;
pub use app::*;
pub use cli::*;
pub use engine::*;
pub use file::*;
pub use fragments::*;
pub use output::*;
pub use pattern::*;
pub use prefilter::*;
pub use search::*;
pub use walk::*;

pub use bytes::Malformed;
pub use heme_regex::{
    M8x32, U8x32, ascii_lower, encode_utf8_at, find_byte, find_byte2, find_byte3, find_non_ascii,
    find_pair_offsets, find_run, from_scalar, from_utf8_lossy, hex_digit_upper, hex_nibble,
    is_ascii, is_ascii_alnum, is_ascii_alpha, is_ascii_digit, load_u16_le, load_u32_le,
    load_u64_le, lower_char, mask64, mask64_2, mask64_3, scalar_at, scalar_len, to_str, utf8_step,
};
pub use os::DirFdExt;
pub use readmap::ReadMap;
pub use std::cmp::Ordering;
pub use std::collections::{HashMap, HashSet};
pub use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize};
pub use std_misc::*;

/// The text was not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFound;

/// Declares an error type for functions that can fail in more than one way.
macro_rules! errors {
    ($(#[$doc:meta])* $name:ident { $($variant:ident($from:ty),)* }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub enum $name { $($variant($from),)* }
        $(impl From<$from> for $name {
            fn from(e: $from) -> $name {
                $name::$variant(e)
            }
        })*
    };
}
errors! {
    /// Why a search stopped.
    SearchError { Errno(os::Errno), NotFound(NotFound), }
}
errors! {
    /// Why a decompressing reader stopped.
    StreamError { Errno(os::Errno), Decompress(DecompressError), }
}
errors! {
    /// Why a run stopped.
    Failure {
        Errno(os::Errno),
        Io(sys::IoError),
        NotFound(NotFound),
        Malformed(Malformed),
        Refused(heme_regex::Refused),
        Fault(Fault),
    }
}
impl From<SearchError> for Failure {
    fn from(e: SearchError) -> Failure {
        match e {
            SearchError::Errno(e) => Failure::Errno(e),
            SearchError::NotFound(e) => Failure::NotFound(e),
        }
    }
}

/// Runs its closure when the scope ends.
pub struct Defer<F: FnMut()>(pub F);
impl<F: FnMut()> Drop for Defer<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}
/// Takes out the item at `i`; not found past the end.
pub fn remove_at<T>(v: &mut Vec<T>, i: usize) -> Result<T, NotFound> {
    if i < v.len() {
        Ok(v.remove(i))
    } else {
        Err(NotFound)
    }
}
/// Appends the UTF-8 form of the scalar `c`.
pub fn push_scalar(out: &mut Vec<u8>, c: u32) {
    let ch = char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER);
    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
}

fn main() -> std::process::ExitCode {
    app::start().into()
}

#[cfg(test)]
mod tests;
