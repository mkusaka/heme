//! The upstream tests of the translated files, and what they need of Blood under another name in Rust (`shim`, `shim3`, `t`).
//! Each test needs a process of its own, which `cargo nextest` gives it: many of them change the pool of the process.
// `0 * 1_000_000` is how a test of Blood says 0 milliseconds.
#![allow(clippy::erasing_op)]
// The reason stands above each statement. rustfmt breaks some of them so that the lint does not find it.
#![allow(
    clippy::undocumented_unsafe_blocks,
    clippy::empty_line_after_doc_comments
)]
mod barrier;
mod blocking;
mod cache_padded;
mod clotmon;
mod futex;
mod latch;
mod mutex;
mod pool;
mod scopes;
mod semaphore;
mod shared;
pub(crate) mod shim;
pub(crate) mod shim3;
mod smoke;
pub(crate) mod t;
mod telemetry;
mod wait_flag;
mod wait_line;
mod width_ctl;
