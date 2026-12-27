//! What this module gives to `std.os`.
pub use super::host::{term_exit_bridge, term_wait_bridge, term_winsize};

pub use super::deps::{
    CNfds, PipePair, PollBatch, PollFd, SigSet, SockValue, Timespec, TtyMode, Winsize,
};
