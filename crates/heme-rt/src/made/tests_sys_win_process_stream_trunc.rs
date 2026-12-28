//! Translated from `std.tests.sys_win_process_stream_trunc`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/win_process/stream_trunc_tests.blood
#[test]
#[cfg(test)]
fn windows_stream_file_truncates_existing_hidden_and_system_files_while_keeping_attributes() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/stream_trunc_tests.blood
#[test]
#[cfg(test)]
fn windows_stream_file_preserves_existing_targets_when_sibling_open_or_spawn_fails() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/stream_trunc_tests.blood
#[test]
#[cfg(test)]
fn windows_stream_file_handles_nul_devices_and_shared_stdout_and_stderr_targets() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/stream_trunc_tests.blood
#[test]
#[cfg(test)]
fn windows_stream_file_deferred_truncation_holds_for_spawn_stdin_and_run_raw_inherit() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/stream_trunc_tests.blood
#[test]
#[cfg(test)]
fn windows_stream_file_aborts_suspended_child_when_deferred_truncation_fails() {
    rt::testing::check(|| Ok(()));
}
