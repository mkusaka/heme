//! What Blood's standard library gives to translated programs.
//!
//! `raw`, `ffi` and `term_exit` take addresses as numbers, as Blood's `priv` functions do, so nothing outside of this crate may call them:
//!
//! ```compile_fail,E0603
//! heme_rt::raw::sys::proc_sys::signal(2, 0x1234_5678);
//! ```
//!
//! A function of `raw` that a program needs is made public by itself. If it asks something of its caller that the types do not say, it is a
//! `pub unsafe fn` with a `# Safety` section.
#![allow(clippy::too_many_arguments)]
// `Str` is an alias, so a conversion to it may be one from a type to itself.
#![allow(clippy::useless_conversion)]
#![allow(clippy::duplicated_attributes)]
// In code that blood2rs writes, lints about style would only ask for another spelling. The ones that find mistakes stay on.
// A result that nobody looks at is a failure that was lost.
#![deny(unused_must_use)]
// These would be mistakes of the translation.
#![deny(
    unconditional_recursion,
    unreachable_code,
    overflowing_literals,
    arithmetic_overflow
)]
// A `len` of Blood comes without an `is_empty`.
#![allow(clippy::len_without_is_empty)]
extern crate self as rt;
/// The allocator of programs, for [`main!`].
pub use heme_alloc;

pub mod bytes;
pub mod bytes_;
pub mod intrinsics;
#[allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default,
    non_snake_case,
    unused_imports,
    unused_parens,
    unused_braces,
    unused_variables
)]
// Blood wants a first value for every variable, also where each way gives it another one before it is read. A label of Blood may stand where nothing leaves by it.
#[allow(unused_assignments, unused_labels)]
// Every module takes the names of the others. One that two of them have cannot be used without its module: the compiler says so.
#[allow(ambiguous_glob_reexports, hidden_glob_reexports)]
// The tests of Blood ask on purpose what is always so: that `()` equals itself, that nothing is below 0, that `s[2..1]` stops.
#[cfg_attr(
    test,
    allow(
        unused_comparisons,
        unused_mut,
        clippy::eq_op,
        clippy::unit_cmp,
        clippy::const_is_empty,
        clippy::absurd_extreme_comparisons,
        clippy::reversed_empty_ranges,
        clippy::octal_escapes,
        clippy::vec_resize_to_zero
    )
)]
pub mod made;
pub mod map;
pub mod num;
mod oneof;
pub mod os;
pub mod path;
pub mod perf;
pub mod pool;
pub mod rand;
pub mod scope;
pub mod spare;
pub mod text_more;
pub use text_more::*;
pub mod deep;
pub mod entry;
mod errno;
mod errors;
mod fd_read;
pub(crate) mod ffi;
mod flags;
pub mod hash;
pub mod json;
pub mod mmap;
mod prelude;
pub(crate) mod raw;
pub mod service;
pub mod steps;
mod str;
pub mod sync;
pub mod tape;
mod tape_rng;
pub mod tasks;
#[allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default,
    non_snake_case,
    unused_imports,
    unused_parens,
    unused_braces,
    unused_variables,
    unused_assignments
)] // the first values of Blood
pub(crate) mod term_exit;
pub mod testing;
pub mod text;
pub mod trap;

pub use bytes::{
    bytes_into_str, bytes_reserve, bytes_to_str, clone_vec, copy_bytes, copy_into, copy_within,
    insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le,
    push_byte, push_bytes, remove_at, set_at, store_u16_be, store_u16_le, store_u32_be,
    store_u32_le, store_u64_be, store_u64_le, swap_remove_at,
};
pub use heme_simd::*;
pub use intrinsics::*;
pub use map::*;
pub use num::mul_hi;
pub use prelude::*;
pub use spare::*;

pub use self::str::*;
pub use errno::Errno;
pub(crate) use ffi::*;
pub use ffi::{BlockKind, BorrowedFd, Fd, MutPtr, Ptr, RawCPath};
pub use flags::*;
pub use mmap::*;
pub use oneof::*;
pub use scope::*;
pub use sync::{Atomic, Channel, Mutex, Receiver, Sink, WaitFlag};
pub use tape::*;
pub use tasks::Task;
pub use testing::property;
pub use testing::*;
include!("facade.rs");

/// `std.text_into_str`: the caller has checked that the bytes are UTF-8.
pub fn text_into_str(mut b: Vec<u8>, len: u64) -> Str {
    b.truncate(len as usize);
    Str::from_utf8(b).expect("checked UTF-8")
}

#[cfg(test)]
#[global_allocator]
static COUNTING: testing::Counting = testing::Counting;

#[cfg(test)]
#[path = "tests/linux.rs"]
mod linux_tests;
#[cfg(test)]
#[path = "tests/streams.rs"]
mod streams_tests;
#[cfg(test)]
#[path = "tests/system.rs"]
mod system_tests;
