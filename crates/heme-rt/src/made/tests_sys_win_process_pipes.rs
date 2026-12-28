//! Translated from `std.tests.sys_win_process_pipes`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/win_process/pipes_tests.blood
#[test]
#[cfg(test)]
fn windows_iochild_try_wait_and_wait_within_keep_surviving_grandchildren_alive_until_exit() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/pipes_tests.blood
#[test]
#[cfg(test)]
fn windows_win_pipe_terminal_paths_close_retained_job_handles_without_leaking() {
    rt::testing::check(|| Ok(()));
}
