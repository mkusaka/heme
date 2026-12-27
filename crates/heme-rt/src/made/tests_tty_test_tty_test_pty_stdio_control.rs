//! Translated from `std.tests.tty_test_tty_test_pty_stdio_control`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys_host_tests.blood
#[cfg(test)]
pub fn setup(master: i32, slave: i32, payload: &[u8]) {
    match TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL.active() {
        Some(layer) => layer.setup(master, slave, payload),
        None => TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL
            .required("TtyTestTtyTestPtyStdioControl")
            .setup(master, slave, payload),
    }
}
#[cfg(test)]
pub fn stderr_text() -> Result<Str, Malformed> {
    match TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL.active() {
        Some(layer) => layer.stderr_text(),
        None => TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL
            .required("TtyTestTtyTestPtyStdioControl")
            .stderr_text(),
    }
}
