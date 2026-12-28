//! `std/rt/term_exit/signal_tests.blood`: what happens when the handler of `SIGTSTP` cannot be installed again.
use crate::term_exit::*;

/// The state and the claim of a session that is suspended. They are given back at the end of a test, also of one that fails.
struct State(u64, u64);
impl Drop for State {
    fn drop(&mut self) {
        te_free(self.0);
        te_free(self.1);
    }
}
fn te_test_make_state(vt_restored: u32, flags_restored: u32) -> State {
    let st = te_alloc_zeroed(TE_STATE_BYTES);
    let s = te_alloc_zeroed(TE_CL_BYTES);
    assert!(st != 0 && s != 0);
    te_st_i32(st, TE_OFF_PHASE, TE_SUSPENDING, Ordering::SeqCst);
    te_st_u32(st, TE_OFF_RESUMED, 1, Ordering::Release);
    te_st_u32(st, TE_OFF_VT_RESTORED, vt_restored, Ordering::Release);
    te_st_u32(st, TE_OFF_FLAGS_RESTORED, flags_restored, Ordering::Release);
    State(st, s)
}

#[test]
fn term_exit_failed_sigtstp_reinstall_records_resume_error_and_avoids_stranding_te_stopped() {
    let cases = [
        (libc::EPERM, 0, libc::EPERM),
        (0, 0, libc::EIO),
        (libc::EPERM, libc::EPIPE, libc::EPIPE),
    ];
    for (install_errno, prior_err, want_err) in cases {
        let state = te_test_make_state(1, 1);
        let (st, s) = (state.0, state.1);
        te_st_i32(st, TE_OFF_RESUME_ERR, prior_err, Ordering::Release);
        let action = te_on_reinstall_fail(st, s, install_errno, 0, 0);
        assert!(matches!(action, TeReinstallAction::Abort));
        assert_eq!(te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst), TE_SUSPENDING);
        assert_eq!(te_ld_u32(st, TE_OFF_RESUMED, Ordering::Acquire), 0);
        assert_eq!(
            te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire),
            want_err
        );
        assert_eq!(te_load_crash_idx(st, Ordering::SeqCst), -1);
        let (_, to_idle) = te_cas_i32(st, TE_OFF_PHASE, TE_SUSPENDING, TE_IDLE);
        assert!(to_idle);
        assert!(te_begin(st));
        te_end(st);
    }
}

#[test]
fn term_exit_failed_sigtstp_reinstall_keeps_snapshot_when_stop_restore_is_incomplete() {
    for (susp_err, vt_restored) in [(libc::EIO, 1), (0, 0)] {
        let state = te_test_make_state(vt_restored, 1);
        let (st, s) = (state.0, state.1);
        let action = te_on_reinstall_fail(st, s, libc::EPERM, susp_err, 0);
        assert!(matches!(action, TeReinstallAction::AbortKeepSnap));
        assert_eq!(te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst), TE_SUSPENDING);
        assert_eq!(
            te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire),
            libc::EPERM
        );
        assert!(te_load_crash_idx(st, Ordering::SeqCst) >= 0);
    }
}

#[test]
fn term_exit_disarmed_or_crash_claimed_sigtstp_reinstall_stops_without_setting_resume_error() {
    let state_d = te_test_make_state(1, 1);
    let (st_d, s_d) = (state_d.0, state_d.1);
    te_st_u32(st_d, TE_OFF_TSTP_DISARMED, 1, Ordering::SeqCst);
    let action = te_on_reinstall_fail(st_d, s_d, libc::EPERM, 0, 0);
    assert!(matches!(action, TeReinstallAction::Stop));
    assert_eq!(te_ld_i32(st_d, TE_OFF_PHASE, Ordering::SeqCst), TE_STOPPED);
    assert_eq!(te_ld_i32(st_d, TE_OFF_RESUME_ERR, Ordering::Acquire), 0);

    let state_c = te_test_make_state(1, 1);
    let (st_c, s_c) = (state_c.0, state_c.1);
    te_st_u32(st_c, TE_OFF_CRASH_CLAIMED, 1, Ordering::SeqCst);
    let action = te_on_reinstall_fail(st_c, s_c, libc::EPERM, 0, 0);
    assert!(matches!(action, TeReinstallAction::Stop));
    assert_eq!(
        te_ld_i32(st_c, TE_OFF_PHASE, Ordering::SeqCst),
        TE_SUSPENDING
    );
    assert_eq!(te_ld_i32(st_c, TE_OFF_RESUME_ERR, Ordering::Acquire), 0);
}
