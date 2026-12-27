//! Translated from `std.sys.WsaPollFd`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/pal/win/net.blood
#[cfg(test)]
impl WsaPollFd {
    /// Constructs a single-socket `WsaPollFd` waiting for `events` (`WSA_POLL*`).
    pub fn new(sock: u64, events: i16) -> WsaPollFd {
        WsaPollFd {
            sock,
            events,
            revents: 0,
            pad: 0,
        }
    }
}
