//! Translated from `std.os.Kevent64`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/poll.blood
impl Kevent64 {
    /// An all-zero `Kevent64`, to fill an event buffer before `Poll.wait` writes into it.
    pub fn zero() -> Kevent64 {
        Kevent64 {
            ident: 0,
            filter: 0,
            flags: 0,
            udata: 0,
            fflags: 0,
            data: 0,
            ext: [0u64; 2],
        }
    }
}

// std/os/poll.blood
impl Kevent64 {
    /// A change for `Poll.wait`: apply `flags` (`EV_*`) to `filter` (`EVFILT_*`) on descriptor
    /// `ident`, tagging its events with `udata`. `fflags`, `data` and `ext` are zero.
    pub fn change(ident: u64, filter: i16, flags: u16, udata: u64) -> Kevent64 {
        Kevent64 {
            ident,
            filter,
            flags,
            udata,
            fflags: 0,
            data: 0,
            ext: [0u64; 2],
        }
    }
}
