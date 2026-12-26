//! `hdu`, disk usage as ranked lists, trees, `du` lines, JSON or an interactive browser: a Rust
//! port of Blood's `apps/bdu`, file by file. `docs/tools/hdu.md` maps the files.
//!
//! Sizes, counts, devices and inodes are all `usize`, where Blood has `u64`.
#![cfg_attr(not(test), no_main)]
// Blood walks buffers by index and passes tables as separate arguments. Keeping both makes the port
// comparable line by line with its source.
#![allow(
    clippy::needless_range_loop,
    clippy::new_without_default,
    clippy::too_many_arguments
)]

mod app;
mod args;
mod fmt;
mod forest;
mod hardlink;
mod json;
mod model;
mod ncdu;
mod os;
mod path;
mod report;
mod scan;
mod std_misc;

mod sum_fast;
mod summary;
mod sync;
mod sys;
mod tui;
mod view;

#[cfg(test)]
mod tests;

// The port keeps Blood's flat namespace: every module sees every item.
use app::*;
use fmt::*;
use forest::*;
use hardlink::*;
use model::*;
use ncdu::*;
use os::DirCalls;
use path::OsPath;
use report::*;
use scan::*;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering as AtomicOrdering};
use std::thread;
use std_misc::*;

use sum_fast::*;
use summary::*;
use sync::{joined, run_workers, task_width};
use tui::*;
use view::*;

const _: () = assert!(usize::BITS == 64, "sizes and inodes need 64 bits");

/// Any of the errors a function of bdu can fail with, for those that have more than one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Io(sys::IoError),
    Fault(Fault),
    Ncdu(NcduError),
    BadSize(BadSize),
}
impl From<sys::IoError> for Failure {
    fn from(e: sys::IoError) -> Failure {
        Failure::Io(e)
    }
}
impl From<Fault> for Failure {
    fn from(e: Fault) -> Failure {
        Failure::Fault(e)
    }
}
impl From<NcduError> for Failure {
    fn from(e: NcduError) -> Failure {
        Failure::Ncdu(e)
    }
}
impl From<BadSize> for Failure {
    fn from(e: BadSize) -> Failure {
        Failure::BadSize(e)
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: std::ffi::c_int, argv: *const *const std::ffi::c_char) -> std::ffi::c_int {
    // Rust's own startup would ignore SIGPIPE before its inherited action could be read.
    let sigpipe = sys::SigpipeGuard::ignore();
    let args = (1..argc.max(1) as usize)
        .map(|i| {
            // SAFETY: the C runtime passes `argc` valid strings.
            unsafe { std::ffi::CStr::from_ptr(*argv.add(i)) }
                .to_bytes()
                .to_vec()
        })
        .collect::<Vec<_>>();
    let code = app::main_with(&args, sigpipe);
    std::process::exit(i32::from(code))
}
