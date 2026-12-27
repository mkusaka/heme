//! `std.test.TrapChild`: a test runs what ends the process in a child.
use crate::raw::sys::test_calls as t;
use crate::{Errno, PipePair, SpawnStatus};

#[allow(dead_code, reason = "only the tests use it")]
type Got<T> = Result<T, Errno>;

pub mod trap_child {
    use super::*;

    #[allow(dead_code, reason = "only the tests use it")]
    pub fn fork() -> Got<i32> {
        match t::fork() {
            -1 => Err(crate::raw::last_errno()),
            pid => Ok(pid),
        }
    }
    #[allow(dead_code, reason = "only the tests use it")]
    pub fn wait(pid: i32, status: &mut SpawnStatus, options: i32) -> Got<i32> {
        t::wait(pid, status, options)
    }
    #[allow(dead_code, reason = "only the tests use it")]
    pub fn pipe(fds: &mut PipePair) -> Got<i32> {
        t::pipe(fds)
    }
    #[allow(dead_code, reason = "only the tests use it")]
    pub fn dup2(from: i32, to: i32) -> Got<i32> {
        t::dup2(from, to)
    }
    #[allow(dead_code, reason = "only the tests use it")]
    pub fn alarm(seconds: u32) -> u32 {
        t::alarm(seconds)
    }
}
