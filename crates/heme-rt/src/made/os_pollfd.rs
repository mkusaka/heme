//! Translated from `std.os.PollFd`.
pub use crate::made::types::*;
use crate::os::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/os/poll.blood
#[cfg(test)]
impl PollFd {
    /// One `poll(2)` entry watching borrowed descriptor `fd` for `events` (`std.os.POLLIN`,
    /// `std.os.POLLOUT`), with `revents` zeroed. Must only be polled while `fd`'s owner stays open.
    pub fn new(fd: BorrowedFd, events: i16) -> PollFd {
        PollFd {
            fd: fd.raw_fd(),
            events,
            revents: 0,
        }
    }
}
