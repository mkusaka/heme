//! `std.os.ExitCleanup`: one action at the end of the process. Translated from `std/os.blood`.
use super::*;

/// An exclusive guard requires an empty slot and cannot be replaced.
pub fn register(out_fd: i32, bytes: &[u8], input_fd: i32, exclusive: i32) -> Result<i32, Errno> {
    let code: i32 = term_exit_register(out_fd, bytes, input_fd, exclusive);
    if code != 0 {
        return Err(Errno { code });
    }
    Ok(0)
}

/// Prepend `off` to the registered inverse snapshot before writing `on` to the registered output, rolling back only when zero bytes were written.
/// Returns an errno (0 on success), as does finish.
pub fn step(on: &[u8], off: &[u8]) -> i32 {
    term_exit_step(on, off)
}

/// Runs the registered cleanup (restoring cooked mode and inverse bytes) and clears the slot.
pub fn finish() -> i32 {
    term_exit_finish()
}

/// Drops the registered cleanup without writing inverse bytes or changing terminal mode.
pub fn clear() -> i32 {
    term_exit_clear()
}
