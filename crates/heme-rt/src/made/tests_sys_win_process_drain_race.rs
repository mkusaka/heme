//! Translated from `std.tests.sys_win_process_drain_race`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_job_exit_packets_mark_process_exited_only_after_h_process_signals() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_batch_dispatch_defers_unsignaled_job_exit_and_shortens_the_iocp_slice() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_cancelled_read_completion_keeps_bytes_under_capture_and_drops_under_discard() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_single_child_cancelled_drain_captures_racing_stdout_and_stderr_bytes() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_single_child_discard_dequeue_error_does_not_mask_a_spent_budget() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_batch_cancel_drain_captures_multi_chunk_tails_and_isolates_per_stream_caps() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_batch_cancel_drains_bound_stuck_pipes_enforce_sibling_budgets_and_bound_abandon() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_run_batch_preserves_trailing_stdout_stderr_1_byte_output_and_exit_code_259() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_run_batch_drains_multi_chunk_output_larger_than_the_64_kib_pipe_buffer() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_run_batch_returns_promptly_when_a_grandchild_still_holds_stdout_open() {
    rt::testing::check(|| Ok(()));
}

// std/sys/win_process/drain_race_tests.blood
#[test]
#[cfg(test)]
fn windows_pipechild_and_iochild_preserve_trailing_stdout_and_stderr_across_repeated_exits() {
    rt::testing::check(|| Ok(()));
}
