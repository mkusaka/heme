//! What Blood's standard library gives to translated programs.
//!
//! `raw`, `ffi` and `term_exit` take addresses as numbers, as Blood's `priv` functions do, so nothing outside of this crate may call them:
//!
//! ```compile_fail,E0603
//! heme_rt::raw::sys::proc_sys::signal(2, 0x1234_5678);
//! ```
//!
//! A function of `raw` that a program needs is made public by itself in [`host`]. If it asks something of its caller that the types do not say,
//! it is a `pub unsafe fn` with a `# Safety` section.
#![allow(clippy::too_many_arguments)]
// `Str` is an alias, so a conversion to it may be one from a type to itself.
#![allow(clippy::useless_conversion)]
#![allow(clippy::duplicated_attributes)]
// In code that blood2rs writes, lints about style would only ask for another spelling. The ones that find mistakes stay on.
// A result that nobody looks at is a failure that was lost.
#![deny(unused_must_use)]
// These would be mistakes of the translation.
#![deny(unconditional_recursion, overflowing_literals, arithmetic_overflow)]
// A test may go on behind a call that cannot answer, and copies what it was lent.
#![cfg_attr(
    test,
    allow(noop_method_call, unreachable_code, clippy::zero_repeat_side_effects)
)]
#![cfg_attr(not(test), deny(unreachable_code))]
// A `len` of Blood comes without an `is_empty`.
#![allow(clippy::len_without_is_empty)]
extern crate self as rt;
/// The allocator of programs, for [`main!`].
pub use heme_alloc;

mod block;
mod btree;
pub use btree::BTreeMap;

/// The ordered terminal capability tiers of Blood's `std.sys.ColorDepth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorDepth {
    Mono,
    C16,
    C256,
    Truecolor,
}
pub mod bytes;
pub mod bytes_;
mod bytes_more;
pub mod heap_slot;
pub mod intrinsics;
#[cfg(test)]
mod legacy_tests;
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
// The formulas of Blood have their constants with all digits, also where Rust has a name for one.
#[allow(clippy::approx_constant)]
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
pub use os::close_quiet;
pub mod path;
pub mod perf;
pub mod rand;
pub mod scope;
pub mod spare;
pub mod text_more;
pub use text_more::*;
mod arena;
pub mod deep;
pub mod enc;
pub mod entry;
mod errno;
mod errors;
mod fd_read;
pub(crate) mod ffi;
mod flags;
mod held;
pub mod host;
pub mod mmap;
mod order;
pub use order::BloodOrd;
pub(crate) mod raw;
pub mod service;
mod shared_rw;
pub mod steps;
pub mod sync;
pub use sync::Shared;
pub mod tape;
mod tape_rng;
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
)]
pub(crate) mod term_exit;
pub use term_exit::std_os::{TermExitBridge, TermWaitBridge, TermWakeHandle};
pub mod hash;
pub mod hot;
pub mod testing;
pub mod text;
mod threads;
pub use threads::{pool, tasks};
pub mod trap;
pub mod vector_storage;
pub use hot::{BoxClaim, BoxKey, BoxLease, BoxTicket};
pub mod json;
mod json_small_int;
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
)]
pub mod slot_map;
pub use slot_map::{Key, SlotMap};
mod prelude;
mod str;

pub use self::str::*;
pub use arena::*;
pub use bytes::eq_bytes;
pub use bytes::len;
pub use bytes::{
    bytes_into_str, bytes_reserve, bytes_to_str, clone_vec, copy_bytes, copy_into, copy_within,
    insert_at, load_u16_be, load_u16_le, load_u32_be, load_u32_le, load_u64_be, load_u64_le,
    push_byte, push_bytes, remove_at, round, set_at, starts, store_u16_be, store_u16_le,
    store_u32_be, store_u32_le, store_u64_be, store_u64_le, swap_remove_at, window,
};
pub use errno::Errno;
pub(crate) use ffi::*;
pub use ffi::{BlockKind, BorrowedFd, Fd, MutPtr, Ptr, RawCPath, cstr_literal};
pub use flags::*;
pub use hash::Blake3;
pub use held::held;
/// `std/math` of Blood: the same bits on every system.
pub use heme_math as math;
pub use heme_simd::*;
pub use intrinsics::*;
pub use map::*;
pub use mmap::*;
pub use num::{f32_max, f32_min, f64_max, f64_min, float_max, float_min, mul_hi};
pub use oneof::*;
pub use prelude::*;
pub use scope::*;
pub use shared_rw::*;
pub use spare::*;
pub use sync::{
    Atomic, Barrier, Channel, ChannelClosed, Mutex, Receiver, RecvTimeoutError, SendError, Sink,
    TryRecvError, WaitFlag,
};
pub use tape::*;
pub use tasks::{CancelToken, Task};
pub use testing::property;
pub use testing::*;
include!("facade.rs");

/// `std.text_into_str`: the caller has checked that the bytes are UTF-8.
pub fn text_into_str(mut b: Vec<u8>, len: u64) -> Str {
    b.truncate(len as usize);
    bytes_into_str(b).expect("checked UTF-8")
}

/// [`text_into_str`] without the check.
///
/// # Safety
///
/// The first `len` bytes are UTF-8.
pub unsafe fn text_into_str_unchecked(mut b: Vec<u8>, len: u64) -> Str {
    b.truncate(len as usize);
    debug_assert!(std::str::from_utf8(&b).is_ok());
    // SAFETY: the caller promises it.
    Str::from(unsafe { String::from_utf8_unchecked(b) })
}

#[cfg(test)]
#[path = "tests/sync.rs"]
mod sync_tests;
#[cfg(test)]
#[path = "tests/tasks.rs"]
mod tasks_tests;
#[cfg(test)]
#[path = "tests/utf8.rs"]
mod utf8_tests;
#[cfg(test)]
#[global_allocator]
static COUNTING: testing::Counting = testing::Counting;
#[cfg(test)]
#[path = "tests/bigint.rs"]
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
    unused_assignments,
    clippy::octal_escapes
)]
mod bigint_tests;
#[cfg(test)]
#[path = "tests/hash_fast.rs"]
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
)]
mod hash_fast_tests;
pub mod sha1;
pub mod sha256;
#[cfg(test)]
#[path = "tests/sha256.rs"]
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
)]
mod sha256_tests;

#[cfg(test)]
#[path = "tests/linux.rs"]
mod linux_tests;
#[cfg(test)]
#[path = "tests/sort_paths.rs"]
mod sort_paths_tests;
#[cfg(test)]
#[allow(warnings)]
#[path = "tests/sort.rs"]
mod sort_tests;
#[cfg(test)]
#[path = "tests/streams.rs"]
mod streams_tests;
#[cfg(test)]
#[path = "tests/system.rs"]
mod system_tests;
