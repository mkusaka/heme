//! Blood's own runtime of threads, translated by blood2rs. Read `../README.md` first.
#![allow(
    clippy::style,
    clippy::complexity,
    clippy::perf,
    clippy::manual_unwrap_or_default
)]
#![allow(
    unused_imports,
    unused_parens,
    unused_braces,
    unused_variables,
    unused_assignments,
    unused_mut,
    unreachable_code
)]
// Blood keeps fields that nothing reads, and functions that only its other programs use.
#![allow(
    dead_code,
    private_interfaces,
    private_bounds,
    ambiguous_glob_reexports,
    hidden_glob_reexports
)]

pub(crate) use crate as rt;
#[cfg(not(loom))]
pub(crate) use crate::Atomic;
pub(crate) use crate::made::types::Duration;
#[cfg(not(loom))]
pub(crate) use crate::sync::Prim;
pub(crate) use crate::{
    AllocBudget, AnyError, CpuArch, Malformed, OneOf2, Os, Overflow, Scoped, Str, Timespec,
    copy_into, target_os,
};
#[cfg(loom)]
pub(crate) use loomed::{Atomic, Word as Prim};
pub(crate) use std::cmp::Ordering;

/// What the rest of heme-rt calls.
#[cfg(not(loom))]
pub mod api;
#[cfg(loom)]
#[path = "models/loomed.rs"]
mod loomed;
#[cfg(all(test, loom))]
mod models;
mod system;
#[cfg(all(test, not(loom)))]
mod tests;
#[cfg(all(test, not(loom)))]
use tests::t;

// Written by blood2rs.
#[cfg(not(loom))]
mod atomic;
mod barrier;
mod blocking;
mod cache_padded;
mod clotmon;
mod futex;
mod latch;
mod mutex;
mod part;
mod pool;
mod scopes;
mod semaphore;
mod shared;
mod telemetry;
mod wait_flag;
mod wait_line;
mod width_ctl;

#[cfg(not(loom))]
pub(crate) use atomic::*;
pub use futex::*;
#[cfg(loom)]
pub(crate) use loomed::park_point;
pub use part::*;
pub use scopes::{CancelToken, Cancelled, NoError, Timeout, sleep};
pub use system::hand::scope_cancelled;
#[cfg(not(loom))]
pub(crate) use system::over;
pub(crate) use system::{
    hand::once_spin_or_park,
    os,
    os::{Futex, LowerHalf},
    regions::*,
    structs::*,
};
pub(crate) use {
    barrier::*, blocking::*, cache_padded::*, clotmon::*, latch::*, mutex::*, pool::*, scopes::*,
    semaphore::*, shared::*, telemetry::*, wait_flag::*, wait_line::*, width_ctl::*,
};
