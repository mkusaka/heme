//! The thread pool, in two versions. `README.md` says how they differ and why the first one is used.
// `--cfg loom` is for the models of `translated`. The rest of the crate keeps the other version then.
#![allow(unexpected_cfgs)]

#[cfg(any(not(feature = "made-pool"), loom))]
mod handwritten;
#[cfg(all(feature = "made-pool", any(not(loom), test)))]
mod translated;

#[cfg(any(not(feature = "made-pool"), loom))]
pub use handwritten::{pool, tasks};
#[cfg(all(feature = "made-pool", not(loom)))]
pub use translated::api::{pool, tasks};
