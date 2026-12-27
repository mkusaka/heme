//! The guard of the terminal: `std/rt/term_exit` and its functions in `std.os`.
//!
//! Puts a terminal into raw mode, waits for input together with size changes and wakes from other threads, and restores
//! it however the process ends: by itself, by a signal, stopped and continued, by a panic or a crash.
//!
//! All files except `sys.rs` and `hooks.rs` are translated by `convert/hdu-hpm/te.py`, statement by statement, so clippy's
//! ideas about style do not apply to them.
#![allow(
    clippy::all,
    unused_parens,
    unused_variables,
    unused_mut,
    unused_unsafe
)]
use crate::os::{Errno, linux};
use crate::{Os, load_u32_le, target_os};
use std::sync::atomic::{Ordering, fence};

mod abi;
mod api;
mod deps;
pub mod exit_cleanup;
mod hooks;
mod host;
mod io;
mod linux_sigaction;
mod signal;
mod state;
pub mod std_os;
mod sys;

pub(crate) use {
    abi::*, api::*, deps::*, hooks::*, host::*, io::*, linux_sigaction::*, signal::*, state::*,
    sys::*,
};
