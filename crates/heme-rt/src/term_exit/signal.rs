//! Translated from `std/rt/term_exit/signal.blood`.
use super::*;

pub fn te_terminate_with_restore(st: u64, signo: i32, need_restore: bool) {
    if target_os() as u8 >= 2 {
        return;
    }
    let all: SigSet = te_sigset_fill();
    let mut prev: SigSet = te_sigset_empty();
    let mut dummy: SigSet = te_sigset_empty();
    let _ = sys::pthread_sigmask(SIG_BLOCK, all, &mut prev);
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        let _ = sys::pthread_sigmask(SIG_SETMASK, prev, &mut dummy);
        return;
    }
    if need_restore {
        let s: u64 = te_ld_u64(st, TE_OFF_PUBLISHED, Ordering::Acquire);
        let _ = te_restore(st, s, true);
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
        te_unpublish_snap(st);
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        let _ = sys::pthread_sigmask(SIG_SETMASK, prev, &mut dummy);
        return;
    }
    let _ = te_sigaction_set(signo, SIG_DFL, 0, te_sigset_empty());
    let one: SigSet = te_sigset_single(signo);
    let _ = sys::pthread_sigmask(SIG_UNBLOCK, one, &mut dummy);
    let _ = sys::raise(signo);
    sys::exit_now(128i32.wrapping_add(signo));
}

#[inline]
pub fn te_terminate(st: u64, signo: i32) {
    te_terminate_with_restore(st, signo, true);
}

#[inline]
pub fn te_ignore_sigtstp() {
    let _ = te_sigaction_set(SIGTSTP, SIG_IGN, 0, te_sigset_empty());
}

pub fn te_disarm_sigtstp(st: u64) {
    te_ignore_sigtstp();
    te_st_u32(st, TE_OFF_TSTP_DISARMED, 1, Ordering::SeqCst);
    te_ignore_sigtstp();
    if te_ld_u32(st, TE_OFF_TSTP_INSTALLING, Ordering::SeqCst) != 0 {
        let saved: i32 = te_get_errno();
        te_wait_atomic_flag_ms(st.wrapping_add(TE_OFF_TSTP_INSTALLING), 0, 5);
        te_set_errno(saved);
        te_ignore_sigtstp();
    }
}

pub fn te_install_sigtstp_guarded(st: u64, handler: u64, flags: i32, mask: SigSet) -> bool {
    let _ =
        atomic_fetch_add_at::<u32>(st.wrapping_add(TE_OFF_TSTP_INSTALLING), 1, Ordering::SeqCst);
    let mut installed: bool = false;
    if te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) == 0
        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
    {
        if te_sigaction_set(SIGTSTP, handler, flags, mask) == 0 {
            installed = true;
        }
    }
    let _ =
        atomic_fetch_sub_at::<u32>(st.wrapping_add(TE_OFF_TSTP_INSTALLING), 1, Ordering::SeqCst);
    if installed
        && (te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0
            || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0)
    {
        te_ignore_sigtstp();
        return false;
    }
    installed
}

#[derive(Clone, Copy)]
pub enum TeReinstallAction {
    Stop,
    Abort,
    AbortKeepSnap,
}

pub fn te_on_reinstall_fail(
    st: u64,
    s: u64,
    install_errno: i32,
    susp_err: i32,
    orig_lo: u64,
) -> TeReinstallAction {
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return TeReinstallAction::Stop;
    }
    let need_restore = susp_err != 0 || te_restore_incomplete(st, s);
    if te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0 {
        let (_, back_stop) = te_cas_i32(st, TE_OFF_PHASE, TE_SUSPENDING, TE_STOPPED);
        if back_stop {
            let f_back = te_drain_pending_fatal(st, true, orig_lo);
            if f_back != 0 {
                te_finish_phase_fatal(st, TE_STOPPED, f_back, need_restore);
            }
        }
        return TeReinstallAction::Stop;
    }
    let err = if install_errno != 0 {
        install_errno
    } else {
        libc::EIO
    };
    te_st_u32(st, TE_OFF_RESUMED, 0, Ordering::Release);
    if te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire) == 0 {
        te_st_i32(st, TE_OFF_RESUME_ERR, err, Ordering::Release);
    }
    if need_restore {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
            te_publish_snap(st, s);
        }
        return TeReinstallAction::AbortKeepSnap;
    }
    TeReinstallAction::Abort
}

/// Normal-context guarded restore of `previous[SIGTSTP]` during `te_unscope`.
pub fn te_restore_sigtstp_guarded(st: u64, src_addr: u64) {
    let _ =
        atomic_fetch_add_at::<u32>(st.wrapping_add(TE_OFF_TSTP_INSTALLING), 1, Ordering::SeqCst);
    let mut installed: bool = false;
    if te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) == 0
        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
    {
        if te_sigaction_restore(SIGTSTP, src_addr) == 0 {
            installed = true;
        }
    }
    let _ =
        atomic_fetch_sub_at::<u32>(st.wrapping_add(TE_OFF_TSTP_INSTALLING), 1, Ordering::SeqCst);
    if installed
        && (te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0
            || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0)
    {
        te_ignore_sigtstp();
    }
}

#[inline]
pub fn te_drain_atomic_pending_fatal(st: u64) -> i32 {
    te_xchg_i32(st, TE_OFF_PENDING_FATAL, 0, Ordering::SeqCst)
}

pub fn te_drain_pending_fatal(st: u64, has_orig: bool, orig_lo: u64) -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    let fatal: i32 = te_drain_atomic_pending_fatal(st);
    if fatal != 0 {
        return fatal;
    }
    let mut pend: SigSet = te_sigset_empty();
    if sys::sigpending(&mut pend) != 0 {
        return 0;
    }
    let pend_lo: u64 = te_sigset_lo(pend);
    let mut i: u64 = 0;
    while i < TE_NSIGNALS {
        let sig: i32 = te_signal_at(i);
        if sig != SIGTSTP
            && te_ld_u32(
                st,
                TE_OFF_CHANGED.wrapping_add(i.wrapping_mul(4)),
                Ordering::Acquire,
            ) != 0
            && (!has_orig || !te_mask_lo_has(orig_lo, sig))
            && te_mask_lo_has(pend_lo, sig)
        {
            return sig;
        }
        i = i.wrapping_add(1);
    }
    0
}

pub fn te_sigpipe_pending_unblocked(has_orig: bool, orig_lo: u64) -> bool {
    if target_os() as u8 >= 2 {
        return false;
    }
    if has_orig && te_mask_lo_has(orig_lo, SIGPIPE) {
        return false;
    }
    let (ok, handler, flags): (bool, u64, i32) = te_sigaction_query(SIGPIPE);
    if ok && (flags & TE_SA_SIGINFO) == 0 && handler == SIG_IGN {
        return false;
    }
    let mut pend: SigSet = te_sigset_empty();
    sys::sigpending(&mut pend) == 0 && te_sigset_has(pend, SIGPIPE)
}

pub fn te_restore_incomplete(st: u64, s: u64) -> bool {
    if s == 0 {
        return false;
    }
    if te_get_fd(s, TE_CL_TTY_ENC) >= 0
        && te_ld_u32(st, TE_OFF_COOKED_RESTORED, Ordering::Acquire) == 0
    {
        return true;
    }
    if te_ld_u32(st, TE_OFF_VT_RESTORED, Ordering::Acquire) == 0 {
        return true;
    }
    te_ld_u32(st, TE_OFF_FLAGS_RESTORED, Ordering::Acquire) == 0
}

pub fn te_finish_phase_fatal(st: u64, from_phase: i32, signo: i32, need_restore: bool) {
    let (_, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, from_phase, TE_TERMINATING);
    if won {
        te_terminate_with_restore(st, signo, need_restore);
    }
}

#[inline]
pub fn te_suspend_done_no_winch(st: u64, tstp_dfl: bool, prev_mask: SigSet, saved_errno: i32) {
    if target_os() as u8 >= 2 {
        return;
    }
    if tstp_dfl
        && (te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0
            || te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0
            || te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst) == TE_TERMINATING)
    {
        te_ignore_sigtstp();
    }
    let mut dummy: SigSet = te_sigset_empty();
    let _ = sys::pthread_sigmask(SIG_SETMASK, prev_mask, &mut dummy);
    te_set_errno(saved_errno);
}

pub fn te_suspend_self(st: u64, has_orig_in: bool, orig_lo_in: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let saved_errno: i32 = te_get_errno();
    let mut tstp_dfl: bool = false;
    let all: SigSet = te_sigset_fill_except(SIGCONT);
    let mut prev_mask: SigSet = te_sigset_empty();
    let mut dummy: SigSet = te_sigset_empty();
    let _ = sys::pthread_sigmask(SIG_BLOCK, all, &mut prev_mask);
    let orig_lo: u64 = if has_orig_in {
        orig_lo_in
    } else {
        te_sigset_lo(prev_mask)
    };
    let s: u64 = te_ld_u64(st, TE_OFF_PUBLISHED, Ordering::Acquire);
    let already_failed: bool = te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire) != 0;
    let mut cur_raw: TtyMode = te_zero_termios();
    let mut had_raw: bool = false;
    let mut raw_cap_err: i32 = 0;
    if s != 0 && !already_failed {
        let tty: i32 = te_get_fd(s, TE_CL_TTY_ENC);
        if tty >= 0 {
            let rc: i32 = loop {
                let r: i32 = sys::tcgetattr(tty, &mut cur_raw);
                if r >= 0 || te_get_errno() != libc::EINTR {
                    break r;
                }
            };
            if rc == 0 {
                had_raw = true;
            } else {
                let e: i32 = te_get_errno();
                raw_cap_err = if e != 0 { e } else { libc::EIO };
            }
        }
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let susp_err: i32 = te_restore(st, s, true);
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let need_stop_restore: bool = susp_err != 0 || te_restore_incomplete(st, s);
    if !need_stop_restore {
        te_unpublish_snap(st);
    } else if s != 0
        && te_load_crash_idx(st, Ordering::SeqCst) < 0
        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
    {
        te_publish_snap(st, s);
    }
    let f1: i32 = te_drain_pending_fatal(st, true, orig_lo);
    if f1 != 0 {
        te_finish_phase_fatal(st, TE_SUSPENDING, f1, need_stop_restore);
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let cont0: u32 = te_ld_u32(st, TE_OFF_CONT_GEN, Ordering::SeqCst);
    tstp_dfl = te_install_sigtstp_guarded(st, SIG_DFL, 0, te_sigset_empty());
    if !tstp_dfl && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let (_, to_stopped): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, TE_SUSPENDING, TE_STOPPED);
    if !to_stopped || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let f2: i32 = te_drain_pending_fatal(st, true, orig_lo);
    if f2 != 0 {
        if tstp_dfl {
            te_disarm_sigtstp(st);
        }
        te_finish_phase_fatal(st, TE_STOPPED, f2, need_stop_restore);
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    if te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let tstp_set: SigSet = te_sigset_single(SIGTSTP);
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0
        || te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) != 0
        || te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst) != TE_STOPPED
    {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    if te_ld_u32(st, TE_OFF_CONT_GEN, Ordering::SeqCst) == cont0 {
        let _ = sys::raise(SIGTSTP);
        let _ = sys::pthread_sigmask(SIG_UNBLOCK, tstp_set, &mut dummy);
    }
    let _ = sys::pthread_sigmask(SIG_BLOCK, tstp_set, &mut dummy);
    let (_, to_susp): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, TE_STOPPED, TE_SUSPENDING);
    if !to_susp || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let f3: i32 = te_drain_pending_fatal(st, true, orig_lo);
    if f3 != 0 {
        if tstp_dfl {
            te_disarm_sigtstp(st);
        }
        te_finish_phase_fatal(st, TE_SUSPENDING, f3, need_stop_restore);
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let mut reentered: bool = false;
    let mut pipe_abort: bool = false;
    let mut replay_err: i32 = 0;
    if s != 0 {
        let sig_addr: u64 = rt_load_u64(st, TE_OFF_ON_SIGNAL_ADDR);
        let reinstalled = te_install_sigtstp_guarded(st, sig_addr, TE_SA_SIGINFO, all);
        let install_errno = if reinstalled { 0 } else { te_get_errno() };
        if !reinstalled && tstp_dfl {
            te_ignore_sigtstp();
        }
        tstp_dfl = false;
        if !reinstalled {
            let action = te_on_reinstall_fail(st, s, install_errno, susp_err, orig_lo);
            if matches!(action, TeReinstallAction::Stop) {
                te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
                return;
            }
            reentered = matches!(action, TeReinstallAction::AbortKeepSnap);
        } else if already_failed {
            if need_stop_restore || te_restore_incomplete(st, s) {
                if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
                    te_publish_snap(st, s);
                }
                reentered = true;
            }
        } else if te_sigpipe_pending_unblocked(true, orig_lo) {
            pipe_abort = true;
            te_st_u32(st, TE_OFF_RESUMED, 0, Ordering::Release);
            if te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire) == 0 {
                te_st_i32(st, TE_OFF_RESUME_ERR, libc::EPIPE, Ordering::Release);
            }
            if need_stop_restore || te_restore_incomplete(st, s) {
                if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
                    te_publish_snap(st, s);
                }
                reentered = true;
            }
        } else {
            let prev_vt_restored: u32 = te_ld_u32(st, TE_OFF_VT_RESTORED, Ordering::Acquire);
            te_publish_snap(st, s);
            if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
                te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
                return;
            }
            let f4: i32 = te_drain_pending_fatal(st, true, orig_lo);
            if f4 != 0 {
                te_finish_phase_fatal(st, TE_SUSPENDING, f4, need_stop_restore);
                te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
                return;
            }
            let mut tc_err: i32 = 0;
            let tty: i32 = te_get_fd(s, TE_CL_TTY_ENC);
            if tty >= 0 {
                if !had_raw {
                    tc_err = if raw_cap_err != 0 {
                        raw_cap_err
                    } else {
                        libc::EIO
                    };
                } else {
                    let mut rc: i32 = -1;
                    loop {
                        let op: i32 = te_tty_op_enter(st);
                        if te_write_aborted(st, TE_WRITE_RESUME) {
                            te_tty_op_leave(st, op);
                            tc_err = libc::EINTR;
                            break;
                        }
                        te_st_u32(st, TE_OFF_COOKED_RESTORED, 0, Ordering::Release);
                        te_st_u32(st, TE_OFF_FLAGS_RESTORED, 0, Ordering::Release);
                        rc = sys::tcsetattr(tty, TCSANOW, cur_raw);
                        let tc_errno: i32 = te_get_errno();
                        if rc == 0 {
                            let mut got_raw: TtyMode = te_zero_termios();
                            let grc: i32 = loop {
                                let r: i32 = sys::tcgetattr(tty, &mut got_raw);
                                if r >= 0
                                    || te_get_errno() != libc::EINTR
                                    || te_write_aborted(st, TE_WRITE_RESUME)
                                {
                                    break r;
                                }
                            };
                            let got_errno: i32 = te_get_errno();
                            te_tty_op_leave(st, op);
                            if grc < 0 {
                                tc_err = if got_errno == libc::EINTR
                                    && te_write_aborted(st, TE_WRITE_RESUME)
                                {
                                    libc::EINTR
                                } else if got_errno != 0 {
                                    got_errno
                                } else {
                                    libc::EIO
                                };
                            } else if !te_termios_eq(got_raw, cur_raw) {
                                tc_err = libc::EIO;
                            }
                            break;
                        }
                        te_tty_op_leave(st, op);
                        if tc_errno != libc::EINTR {
                            tc_err = if tc_errno != 0 { tc_errno } else { libc::EIO };
                            break;
                        }
                    }
                    if rc == 0 && tc_err == 0 {
                        reentered = true;
                    }
                }
            }
            let tty_needs_cooked: bool = reentered || (tty >= 0 && tc_err != 0);
            if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
                if tty_needs_cooked {
                    te_cooked_force(s);
                }
                te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
                return;
            }
            let f5: i32 = te_drain_pending_fatal(st, true, orig_lo);
            if f5 != 0 {
                let need_fatal_restore: bool = tty_needs_cooked || need_stop_restore;
                if !need_fatal_restore {
                    let _ = te_restore_blocking_flags(
                        st,
                        tty,
                        te_ld_i32(s, TE_CL_TTY_FLAGS, Ordering::Relaxed),
                        false,
                    );
                    let _ = te_restore_blocking_flags(
                        st,
                        te_get_fd(s, TE_CL_OUT_ENC),
                        te_ld_i32(s, TE_CL_OUT_FLAGS, Ordering::Relaxed),
                        false,
                    );
                }
                te_finish_phase_fatal(st, TE_SUSPENDING, f5, need_fatal_restore);
                te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
                return;
            }
            let mut replay_wrote: bool = false;
            if tc_err != 0 {
                replay_err = tc_err;
            } else {
                te_set_vt_restored(st, 0);
                te_st_u32(st, TE_OFF_FLAGS_RESTORED, 0, Ordering::Release);
                let (re, rw): (i32, bool) = te_replay_resume_bytes(st, s, TE_WRITE_RESUME);
                replay_err = re;
                replay_wrote = rw;
                if replay_err != 0 && !replay_wrote {
                    te_set_vt_restored(st, prev_vt_restored);
                }
                if replay_wrote {
                    reentered = true;
                }
            }
            let replay_failed: bool = replay_err != 0
                && !(replay_err == libc::EINTR && te_write_aborted(st, TE_WRITE_RESUME));
            if replay_failed {
                te_st_u32(st, TE_OFF_RESUMED, 0, Ordering::Release);
                te_st_i32(st, TE_OFF_RESUME_ERR, replay_err, Ordering::Release);
            }
            if te_sigpipe_pending_unblocked(true, orig_lo) {
                pipe_abort = true;
                te_st_u32(st, TE_OFF_RESUMED, 0, Ordering::Release);
                if te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire) == 0 {
                    te_st_i32(st, TE_OFF_RESUME_ERR, libc::EPIPE, Ordering::Release);
                }
            }
            if replay_failed || pipe_abort {
                if !replay_wrote {
                    te_set_vt_restored(st, prev_vt_restored);
                }
                let mut rb_incomplete: bool = false;
                if reentered
                    || (tty >= 0 && tc_err != 0)
                    || te_ld_u32(st, TE_OFF_COOKED_RESTORED, Ordering::Acquire) == 0
                {
                    if te_cooked(st, s) == 0
                        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
                    {
                        te_st_u32(st, TE_OFF_COOKED_RESTORED, 1, Ordering::Release);
                    } else {
                        rb_incomplete = true;
                    }
                    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
                        te_cooked_force(s);
                    }
                }
                if te_ld_u32(st, TE_OFF_VT_RESTORED, Ordering::Acquire) == 0
                    && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
                {
                    let (rb_err, se, ss): (i32, bool, bool) = te_restore_abnormal_tail(st, s, 0);
                    if rb_err == 0 && !se && !ss {
                        te_set_vt_restored(st, 1);
                    } else {
                        rb_incomplete = true;
                    }
                }
                let (pfe, flags_done): (i32, bool) = te_restore_pair_flags(st, s, false);
                if pfe != 0 || !flags_done {
                    rb_incomplete = true;
                }
                reentered = rb_incomplete;
                if !rb_incomplete && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
                    te_unpublish_snap(st);
                }
            } else if (tty >= 0 && tc_err != 0) || need_stop_restore || te_restore_incomplete(st, s)
            {
                reentered = true;
            }
        }
    }
    let f6: i32 = te_drain_pending_fatal(st, true, orig_lo);
    if f6 != 0 {
        if s != 0 && !reentered {
            let _ = te_restore_blocking_flags(
                st,
                te_get_fd(s, TE_CL_TTY_ENC),
                te_ld_i32(s, TE_CL_TTY_FLAGS, Ordering::Relaxed),
                false,
            );
            let _ = te_restore_blocking_flags(
                st,
                te_get_fd(s, TE_CL_OUT_ENC),
                te_ld_i32(s, TE_CL_OUT_FLAGS, Ordering::Relaxed),
                false,
            );
        }
        te_finish_phase_fatal(st, TE_SUSPENDING, f6, reentered);
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    if !pipe_abort && replay_err == 0 && te_ld_i32(st, TE_OFF_RESUME_ERR, Ordering::Acquire) == 0 {
        te_st_u32(st, TE_OFF_RESUMED, 1, Ordering::Release);
    }
    let (_, to_idle): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, TE_SUSPENDING, TE_IDLE);
    if !to_idle || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    // Only touch atomic pending_fatal after releasing IDLE: another thread may immediately call
    // scope()/unscope() and mutate changed[].
    let f7: i32 = te_drain_atomic_pending_fatal(st);
    if f7 != 0 {
        te_dispatch_signal(st, f7, false, 0);
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    if pipe_abort {
        te_suspend_done_no_winch(st, tstp_dfl, prev_mask, saved_errno);
        return;
    }
    let _ = sys::pthread_sigmask(SIG_SETMASK, prev_mask, &mut dummy);
    let _ = sys::kill(sys::getpid(), SIGWINCH);
    te_set_errno(saved_errno);
}

pub fn te_dispatch_signal(st: u64, signo: i32, has_orig: bool, orig_lo: u64) {
    let saved_errno: i32 = te_get_errno();
    let mut expected: i32 = TE_IDLE;
    loop {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            break;
        }
        if expected == TE_IDLE {
            let next: i32 = if signo == SIGTSTP {
                TE_SUSPENDING
            } else {
                TE_TERMINATING
            };
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, next);
            if won {
                if next == TE_SUSPENDING {
                    te_suspend_self(st, has_orig, orig_lo);
                } else {
                    te_terminate(st, signo);
                }
                break;
            }
            expected = prev;
        } else if expected == TE_WRITING {
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, signo);
            if won {
                break;
            }
            expected = prev;
        } else if expected == SIGTSTP && signo != SIGTSTP {
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, signo);
            if won {
                break;
            }
            expected = prev;
        } else if expected == TE_SUSPENDING && signo != SIGTSTP {
            let (_, _): (i32, bool) = te_cas_i32(st, TE_OFF_PENDING_FATAL, 0, signo);
            expected = te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst);
            if expected == TE_SUSPENDING {
                break;
            }
        } else if expected == TE_STOPPED && signo != SIGTSTP {
            te_disarm_sigtstp(st);
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, TE_TERMINATING);
            if won {
                let need: bool = te_load_crash_idx(st, Ordering::SeqCst) >= 0
                    || te_restore_incomplete(
                        st,
                        te_ld_u64(st, TE_OFF_PUBLISHED, Ordering::Acquire),
                    );
                te_terminate_with_restore(st, signo, need);
                break;
            }
            expected = prev;
        } else {
            break;
        }
    }
    te_set_errno(saved_errno);
}

/// Async-signal-safe `SA_SIGINFO` handler for `SIGHUP`, `SIGINT`, `SIGQUIT`, `SIGTERM`, `SIGTSTP`.
pub fn te_on_signal(signo: i32, _info: u64, uctx: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let st: u64 = te_get_state();
    if st == 0 {
        return;
    }
    let has_orig: bool = uctx != 0;
    let mut orig_lo: u64 = 0;
    if has_orig {
        let off: u64 = te_ld_u32(st, TE_OFF_UC_MASK_OFF, Ordering::Relaxed) as u64;
        let sz: u32 = te_ld_u32(st, TE_OFF_UC_MASK_SZ, Ordering::Relaxed);
        if sz == 4 {
            orig_lo = atomic_load_at::<u32>(uctx.wrapping_add(off), Ordering::Relaxed) as u64;
        } else {
            orig_lo = rt_load_u64(uctx, off);
        }
    }
    te_dispatch_signal(st, signo, has_orig, orig_lo);
}

/// Async-signal-safe `SIGCONT` handler bumping `g_cont_gen` for double-stop prevention.
pub fn te_on_sigcont(_signo: i32) {
    if target_os() as u8 >= 2 {
        return;
    }
    let st: u64 = te_get_state();
    if st == 0 {
        return;
    }
    let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TE_OFF_CONT_GEN), 1, Ordering::SeqCst);
}

// ---- Transaction locking (`begin` / `end`) and `scope` / `unscope` (normal context) ----
pub fn te_begin(st: u64) -> bool {
    if target_os() as u8 >= 2 {
        return false;
    }
    te_lock(st);
    loop {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_unlock(st);
            return false;
        }
        let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, TE_IDLE, TE_WRITING);
        if won {
            if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
                te_st_i32(st, TE_OFF_PHASE, TE_TERMINATING, Ordering::SeqCst);
                te_unlock(st);
                return false;
            }
            return true;
        }
        if prev == TE_TERMINATING || prev > 0 {
            te_unlock(st);
            return false;
        }
        let _ = sys::sched_yield();
    }
}

pub fn te_end_with_mask(st: u64, has_orig: bool, orig_lo: u64) {
    let mut expected: i32 = TE_WRITING;
    loop {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_st_i32(st, TE_OFF_PHASE, TE_TERMINATING, Ordering::SeqCst);
            te_unlock(st);
            return;
        }
        if expected == TE_WRITING {
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, TE_IDLE);
            if won {
                te_unlock(st);
                return;
            }
            expected = prev;
        } else if expected == SIGTSTP {
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, TE_SUSPENDING);
            if won {
                te_suspend_self(st, has_orig, orig_lo);
                te_unlock(st);
                return;
            }
            expected = prev;
        } else if expected > 0 {
            let signo: i32 = expected;
            let (prev, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, expected, TE_TERMINATING);
            if won {
                te_terminate(st, signo);
                te_unlock(st);
                return;
            }
            expected = prev;
        } else {
            te_unlock(st);
            return;
        }
    }
}

#[inline]
pub fn te_end(st: u64) {
    te_end_with_mask(st, false, 0);
}

pub fn te_unscope(st: u64) {
    let mut i: u64 = 0;
    while i < TE_NSIGNALS {
        if te_ld_u32(
            st,
            TE_OFF_CHANGED.wrapping_add(i.wrapping_mul(4)),
            Ordering::Acquire,
        ) != 0
        {
            let sig: i32 = te_signal_at(i);
            let src_addr: u64 = st
                .wrapping_add(TE_OFF_PREVIOUS)
                .wrapping_add(i.wrapping_mul(TE_SIGACTION_STRIDE));
            if sig == SIGTSTP {
                te_restore_sigtstp_guarded(st, src_addr);
            } else {
                let _ = te_sigaction_restore(sig, src_addr);
            }
            te_st_u32(
                st,
                TE_OFF_CHANGED.wrapping_add(i.wrapping_mul(4)),
                0,
                Ordering::Release,
            );
        }
        i = i.wrapping_add(1);
    }
    let cont_addr: u64 = rt_load_u64(st, TE_OFF_ON_SIGCONT_ADDR);
    let (ok, handler, flags): (bool, u64, i32) = te_sigaction_query(SIGCONT);
    if ok && (flags & TE_SA_SIGINFO) == 0 && handler == cont_addr {
        let _ = te_sigaction_set(SIGCONT, SIG_DFL, 0, te_sigset_empty());
    }
}

pub fn te_scope(st: u64) -> i32 {
    let sig_addr: u64 = rt_load_u64(st, TE_OFF_ON_SIGNAL_ADDR);
    let cont_addr: u64 = rt_load_u64(st, TE_OFF_ON_SIGCONT_ADDR);
    let mask: SigSet = te_sigset_fill_except(SIGCONT);
    let mut i: u64 = 0;
    while i < TE_NSIGNALS {
        let sig: i32 = te_signal_at(i);
        let dst_addr: u64 = st
            .wrapping_add(TE_OFF_PREVIOUS)
            .wrapping_add(i.wrapping_mul(TE_SIGACTION_STRIDE));
        let (ok, prev_h, prev_fl): (bool, u64, i32) = te_sigaction_save(sig, dst_addr);
        if !ok {
            let saved: i32 = te_get_errno();
            te_unscope(st);
            return if saved != 0 { saved } else { libc::EIO };
        }
        if (prev_fl & TE_SA_SIGINFO) == 0 && prev_h == SIG_DFL {
            if sig == SIGTSTP {
                if !te_install_sigtstp_guarded(st, sig_addr, TE_SA_SIGINFO, mask) {
                    if te_ld_u32(st, TE_OFF_TSTP_DISARMED, Ordering::SeqCst) == 0
                        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
                    {
                        let saved: i32 = te_get_errno();
                        te_unscope(st);
                        return if saved != 0 { saved } else { libc::EIO };
                    }
                } else {
                    te_st_u32(
                        st,
                        TE_OFF_CHANGED.wrapping_add(i.wrapping_mul(4)),
                        1,
                        Ordering::Release,
                    );
                }
            } else {
                if te_sigaction_set(sig, sig_addr, TE_SA_SIGINFO, mask) < 0 {
                    let saved: i32 = te_get_errno();
                    te_unscope(st);
                    return if saved != 0 { saved } else { libc::EIO };
                }
                te_st_u32(
                    st,
                    TE_OFF_CHANGED.wrapping_add(i.wrapping_mul(4)),
                    1,
                    Ordering::Release,
                );
            }
        }
        i = i.wrapping_add(1);
    }
    let (cok, ch, cfl): (bool, u64, i32) = te_sigaction_query(SIGCONT);
    if cok && (cfl & TE_SA_SIGINFO) == 0 && ch == SIG_DFL {
        let _ = te_sigaction_set(SIGCONT, cont_addr, TH_SA_RESTART, te_sigset_empty());
    }
    0
}

// ---- Crash-only async restore & synchronous abnormal-exit restore ----
pub fn te_quiesce_tty_ops(st: u64, me: u64) -> bool {
    let mut i: i32 = 0;
    while i < 200 {
        if !te_has_peer_tty_ops(st, me) {
            return true;
        }
        te_sleep_us(100);
        i = i.wrapping_add(1);
    }
    !te_has_peer_tty_ops(st, me)
}

pub fn te_wait_crash_done(st: u64) {
    if te_ld_u32(st, TE_OFF_CRASH_DONE, Ordering::Acquire) != 0 {
        return;
    }
    let saved: i32 = te_get_errno();
    te_wait_atomic_flag_ms(st.wrapping_add(TE_OFF_CRASH_DONE), 1, 50);
    te_set_errno(saved);
}

/// Async-signal-safe POSIX half of `blood_restore_abnormal_exit_async`.
pub fn te_restore_abnormal_exit_async() {
    if target_os() as u8 >= 2 {
        return;
    }
    let st: u64 = te_get_state();
    if st == 0 {
        return;
    }
    let saved_errno: i32 = te_get_errno();
    te_disarm_sigtstp(st);
    if atomic_swap_at::<u32>(st.wrapping_add(TE_OFF_CRASH_CLAIMED), 1, Ordering::SeqCst) != 0 {
        te_wait_crash_done(st);
        te_set_errno(saved_errno);
        return;
    }
    let prev_phase: i32 = te_xchg_i32(st, TE_OFF_PHASE, TE_TERMINATING, Ordering::SeqCst);
    if prev_phase == TE_STOPPED || prev_phase == TE_SUSPENDING {
        te_ignore_sigtstp();
    }
    let idx: i32 = te_load_crash_idx(st, Ordering::SeqCst);
    if idx == 0 || idx == 1 {
        let snap: u64 = te_snap_at(st, idx);
        let pipe_sig: SigSet = te_sigset_single(SIGPIPE);
        let mut dummy: SigSet = te_sigset_empty();
        let _ = sys::pthread_sigmask(SIG_BLOCK, pipe_sig, &mut dummy);
        let me: u64 = te_current_tty_op_tid();
        let mut drained: bool = te_quiesce_tty_ops(st, me);
        if !drained && !te_has_peer_tty_ops(st, me) {
            drained = true;
        }
        let tty: i32 = te_get_fd(snap, TE_SNAP_TTY_ENC);
        if tty >= 0 {
            let attrs: TtyMode = te_load_termios(snap, TE_SNAP_ATTRS);
            let mut tries: i32 = 0;
            while tries < 16 {
                if sys::tcsetattr(tty, TCSANOW, attrs) == 0 || te_get_errno() != libc::EINTR {
                    break;
                }
                tries = tries.wrapping_add(1);
            }
            let _ = sys::tcflush(tty, TH_TCIFLUSH);
        }
        let out_fd: i32 = te_get_fd(snap, TE_SNAP_OUT_ENC);
        if drained && te_ld_u32(snap, TE_SNAP_VT_RESTORED, Ordering::Acquire) == 0 {
            let flags: i32 = sys::fcntl(out_fd, F_GETFL, 0);
            if flags >= 0
                && ((flags & O_NONBLOCK) != 0
                    || sys::fcntl(out_fd, F_SETFL, flags | O_NONBLOCK) == 0)
            {
                if te_ld_u32(snap, TE_SNAP_RAW_HOST, Ordering::Relaxed) != 0 {
                    te_write_all_async(out_fd, st.wrapping_add(TE_OFF_OSC8_CLOSE), TE_OSC8_LEN);
                }
                let data: u64 = rt_load_u64(snap, TE_SNAP_DATA);
                let slen: u64 = rt_load_u64(snap, TE_SNAP_LEN);
                if data != 0 && slen > 0 {
                    te_write_all_async(out_fd, data, slen);
                }
            }
        }
        te_restore_temp_nb_async(st);
        if tty >= 0 {
            let _ = sys::fcntl(
                tty,
                F_SETFL,
                te_ld_i32(snap, TE_SNAP_TTY_FLAGS, Ordering::Relaxed),
            );
        }
        let _ = sys::fcntl(
            out_fd,
            F_SETFL,
            te_ld_i32(snap, TE_SNAP_OUT_FLAGS, Ordering::Relaxed),
        );
    } else {
        let _ = te_quiesce_tty_ops(st, te_current_tty_op_tid());
        te_restore_temp_nb_async(st);
    }
    te_st_u32(st, TE_OFF_CRASH_DONE, 1, Ordering::Release);
    te_set_errno(saved_errno);
}

/// Synchronous POSIX half of `blood_restore_abnormal_exit` (called on the way to `_exit`).
/// Falls back to the lock-free async path if the mutex is busy or `phase != IDLE`.
pub fn te_restore_abnormal_exit() {
    if target_os() as u8 >= 2 {
        return;
    }
    let st: u64 = te_get_state();
    if st == 0 {
        return;
    }
    if !te_trylock(st) {
        te_restore_abnormal_exit_async();
        return;
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_unlock(st);
        te_wait_crash_done(st);
        return;
    }
    let (_, won): (i32, bool) = te_cas_i32(st, TE_OFF_PHASE, TE_IDLE, TE_WRITING);
    if !won {
        te_unlock(st);
        te_restore_abnormal_exit_async();
        return;
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_st_i32(st, TE_OFF_PHASE, TE_TERMINATING, Ordering::SeqCst);
        te_unlock(st);
        te_wait_crash_done(st);
        return;
    }
    {
        let _ = te_finish_locked(st, 2);
    }
    te_end(st);
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        te_wait_crash_done(st);
    }
}
