//! What this module gives to `std.os`.
pub use super::api::{
    term_exit_abort_enter, term_exit_enter_raw, term_exit_finish_for, term_exit_owns_out_fd,
    term_exit_read_owned_once, term_exit_replay_resume, term_exit_resume_err,
    term_exit_resume_err_for, term_exit_resume_err_for_wait, term_exit_set_prop_for,
    term_exit_step_for, term_exit_take_resumed, term_exit_wait_watch_tty, term_exit_write_bounded,
    term_exit_write_owned_once,
};
pub use super::deps::{
    CNfds, PipePair, PollBatch, PollFd, SigSet, SockValue, Timespec, TtyMode, Winsize,
};
pub use super::exit_cleanup;
pub use super::host::{
    TERM_EXIT_BRIDGE, TERM_WAIT_BRIDGE, TermExitBridge, TermWaitBridge, TermWakeHandle, term_abort,
    term_enter, term_exit_bridge, term_leave, term_poll, term_read_once, term_wait,
    term_wait_bridge, term_wait_ex, term_wait_ex_for, term_wait_for, term_wake_close,
    term_wake_open, term_winsize, term_write_once,
};
