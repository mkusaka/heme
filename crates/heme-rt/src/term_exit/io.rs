//! Translated from `std/rt/term_exit/io.blood`.
use super::*;

#[inline]
pub fn te_sleep_us(usec: i32) {
    if target_os() as u8 >= 2 {
        return;
    }
    let mut tv: TeTimeval = TeTimeval {
        sec: 0,
        usec,
        pad: 0,
    };
    let _ = sys::select_sleep(0, None, None, None, &mut tv);
}

pub fn te_monotonic_ms() -> i64 {
    if target_os() as u8 >= 2 {
        return -1;
    }
    let mut ts: Timespec = Timespec { sec: 0, nsec: 0 };
    if sys::clock_gettime(CLOCK_MONOTONIC, &mut ts) < 0 {
        return -1;
    }
    ts.sec
        .wrapping_mul(1000)
        .wrapping_add((ts.nsec / TE_NS_PER_MS))
}

#[inline]
pub fn te_deadline_after_ms(delta_ms: i64) -> i64 {
    let now: i64 = te_monotonic_ms();
    if now < 0 {
        return -1;
    }
    if now > TE_INT64_MAX.wrapping_sub(delta_ms) {
        return TE_INT64_MAX;
    }
    now.wrapping_add(delta_ms)
}

/// Async-signal-safe bounded wait until `atomic_load<u32>(flag_addr, Acquire) == want` or
/// `max_ms` monotonic milliseconds elapse. Does not preserve `errno`; callers save/restore it.
pub fn te_wait_atomic_flag_ms(flag_addr: u64, want: u32, max_ms: i32) {
    if target_os() as u8 >= 2 {
        return;
    }
    if max_ms <= 0 || atomic_load_at::<u32>(flag_addr, Ordering::Acquire) == want {
        return;
    }
    let limit_ns: i64 = (max_ms as i64).wrapping_mul(TE_NS_PER_MS);
    let max_iters: i64 = (max_ms as i64).wrapping_mul(1000);
    let fallback_iters: i64 = (max_ms as i64).wrapping_mul(10);
    let max_dsec: i64 = TE_INT64_MAX.wrapping_sub(TE_NS_PER_SEC) / TE_NS_PER_SEC;
    let mut start: Timespec = Timespec { sec: 0, nsec: 0 };
    let mut have_clock: bool = sys::clock_gettime(CLOCK_MONOTONIC, &mut start) == 0;
    let mut iters: i64 = 0;
    loop {
        if atomic_load_at::<u32>(flag_addr, Ordering::Acquire) == want {
            break;
        }
        let mut usec: i64 = 100;
        if have_clock {
            if iters >= max_iters {
                break;
            }
            if iters > 0 {
                let mut now: Timespec = Timespec { sec: 0, nsec: 0 };
                if sys::clock_gettime(CLOCK_MONOTONIC, &mut now) != 0 {
                    have_clock = false;
                    if iters >= fallback_iters {
                        break;
                    }
                } else {
                    let mut dsec: i64 = now.sec.wrapping_sub(start.sec);
                    let mut dnsec: i64 = now.nsec.wrapping_sub(start.nsec);
                    if dsec < 0 || (dsec == 0 && dnsec < 0) {
                        start = now;
                        dsec = 0;
                        dnsec = 0;
                    }
                    let rem_ns: i64 = if dsec > max_dsec {
                        0
                    } else {
                        limit_ns.wrapping_sub(dsec.wrapping_mul(TE_NS_PER_SEC).wrapping_add(dnsec))
                    };
                    if rem_ns <= 0 {
                        break;
                    }
                    let u: i64 = rem_ns.wrapping_add(999) / 1000;
                    usec = if u > 100 {
                        100
                    } else if u < 1 {
                        1
                    } else {
                        u
                    };
                }
            }
        } else if iters >= fallback_iters {
            break;
        }
        te_sleep_us(usec as i32);
        iters = iters.wrapping_add(1);
    }
}

// ---- Double-buffered crash snapshots ----
#[inline]
pub fn te_snap_slot_cap(snap: u64) -> u64 {
    let dyn_b: u64 = rt_load_u64(snap, TE_SNAP_DYN_BYTES);
    let dyn_c: u64 = rt_load_u64(snap, TE_SNAP_DYN_CAP);
    if dyn_b != 0 && dyn_c > TE_CRASH_SNAP_CAP {
        dyn_c
    } else {
        TE_CRASH_SNAP_CAP
    }
}

pub fn te_copy_snap_contents(dst: u64, src: u64) {
    te_st_u32(
        dst,
        TE_SNAP_OUT_ENC,
        te_ld_u32(src, TE_SNAP_OUT_ENC, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_TTY_ENC,
        te_ld_u32(src, TE_SNAP_TTY_ENC, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_OUT_FLAGS,
        te_ld_u32(src, TE_SNAP_OUT_FLAGS, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_TTY_FLAGS,
        te_ld_u32(src, TE_SNAP_TTY_FLAGS, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_RAW_HOST,
        te_ld_u32(src, TE_SNAP_RAW_HOST, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_VT_RESTORED,
        te_ld_u32(src, TE_SNAP_VT_RESTORED, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_copy_termios(dst, TE_SNAP_ATTRS, src, TE_SNAP_ATTRS);
    let mut len: u64 = rt_load_u64(src, TE_SNAP_LEN);
    let cap: u64 = te_snap_slot_cap(dst);
    if len > cap {
        len = cap;
    }
    let dyn_b: u64 = rt_load_u64(dst, TE_SNAP_DYN_BYTES);
    let buf: u64 = if len > TE_CRASH_SNAP_CAP && dyn_b != 0 {
        dyn_b
    } else {
        dst.wrapping_add(TE_SNAP_INLINE)
    };
    let src_data: u64 = rt_load_u64(src, TE_SNAP_DATA);
    if len > 0 && src_data != 0 {
        te_copy_bytes(buf, 0, src_data, 0, len);
    } else {
        len = 0;
    }
    rt_store_u64(dst, TE_SNAP_DATA, buf);
    rt_store_u64(dst, TE_SNAP_LEN, len);
}

/// Pre-grows both snapshot slots to hold at least `need` bytes (normal context only, under `lock`).
/// Preserves Dekker `SeqCst` ordering with `te_restore_abnormal_exit_async` before freeing old buffers.
pub fn te_ensure_snap_cap(st: u64, need: u64) -> i32 {
    if need <= TE_CRASH_SNAP_CAP {
        return 0;
    }
    let s0: u64 = te_snap_at(st, 0);
    let s1: u64 = te_snap_at(st, 1);
    if te_snap_slot_cap(s0) >= need && te_snap_slot_cap(s1) >= need {
        return 0;
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return libc::EINTR;
    }
    let half_max: u64 = TE_SIZE_MAX >> 1u64;
    let mut cap: u64 = TE_CRASH_SNAP_CAP;
    while cap < need {
        if cap > half_max {
            cap = need;
            break;
        }
        cap = cap << 1u64;
    }
    let buf0: u64 = if te_snap_slot_cap(s0) < need {
        rt_alloc_host(cap)
    } else {
        0
    };
    if te_snap_slot_cap(s0) < need && buf0 == 0 {
        return libc::ENOMEM;
    }
    let buf1: u64 = if te_snap_slot_cap(s1) < need {
        rt_alloc_host(cap)
    } else {
        0
    };
    if te_snap_slot_cap(s1) < need && buf1 == 0 {
        te_free(buf0);
        return libc::ENOMEM;
    }
    let cur: i32 = te_load_crash_idx(st, Ordering::Relaxed);
    if cur != 0 && cur != 1 {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_free(buf0);
            te_free(buf1);
            return libc::EINTR;
        }
        let mut old0: u64 = 0;
        let mut old1: u64 = 0;
        if buf0 != 0 {
            old0 = rt_load_u64(s0, TE_SNAP_DYN_BYTES);
            rt_store_u64(s0, TE_SNAP_DYN_BYTES, buf0);
            rt_store_u64(s0, TE_SNAP_DYN_CAP, cap);
            rt_store_u64(s0, TE_SNAP_DATA, 0);
            rt_store_u64(s0, TE_SNAP_LEN, 0);
        }
        if buf1 != 0 {
            old1 = rt_load_u64(s1, TE_SNAP_DYN_BYTES);
            rt_store_u64(s1, TE_SNAP_DYN_BYTES, buf1);
            rt_store_u64(s1, TE_SNAP_DYN_CAP, cap);
            rt_store_u64(s1, TE_SNAP_DATA, 0);
            rt_store_u64(s1, TE_SNAP_LEN, 0);
        }
        te_free(old0);
        te_free(old1);
        return 0;
    }
    let other: i32 = if cur == 0 { 1 } else { 0 };
    let s_cur: u64 = te_snap_at(st, cur);
    let s_other: u64 = te_snap_at(st, other);
    let buf_other: u64 = if other == 0 { buf0 } else { buf1 };
    let buf_cur: u64 = if cur == 0 { buf0 } else { buf1 };
    let mut old_other: u64 = 0;
    let mut old_cur: u64 = 0;
    if buf_other != 0 {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_free(buf0);
            te_free(buf1);
            return libc::EINTR;
        }
        old_other = rt_load_u64(s_other, TE_SNAP_DYN_BYTES);
        rt_store_u64(s_other, TE_SNAP_DYN_BYTES, buf_other);
        rt_store_u64(s_other, TE_SNAP_DYN_CAP, cap);
        rt_store_u64(s_other, TE_SNAP_DATA, 0);
        rt_store_u64(s_other, TE_SNAP_LEN, 0);
    }
    if buf_cur != 0 {
        te_copy_snap_contents(s_other, s_cur);
        te_store_crash_idx(st, other, Ordering::SeqCst);
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_free(buf_cur);
            return libc::EINTR;
        }
        old_cur = rt_load_u64(s_cur, TE_SNAP_DYN_BYTES);
        rt_store_u64(s_cur, TE_SNAP_DYN_BYTES, buf_cur);
        rt_store_u64(s_cur, TE_SNAP_DYN_CAP, cap);
        rt_store_u64(s_cur, TE_SNAP_DATA, 0);
        rt_store_u64(s_cur, TE_SNAP_LEN, 0);
    }
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
        te_free(old_other);
        te_free(old_cur);
    }
    0
}

/// Frees dynamic crash-snapshot backing buffers (normal context only).
pub fn te_release_snaps(st: u64) {
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return;
    }
    let mut i: i32 = 0;
    while i < 2 {
        let sn: u64 = te_snap_at(st, i);
        te_free(rt_load_u64(sn, TE_SNAP_DYN_BYTES));
        rt_store_u64(sn, TE_SNAP_DYN_BYTES, 0);
        rt_store_u64(sn, TE_SNAP_DYN_CAP, 0);
        rt_store_u64(sn, TE_SNAP_DATA, 0);
        rt_store_u64(sn, TE_SNAP_LEN, 0);
        i = i.wrapping_add(1);
    }
}

pub fn te_publish_snap_ex(st: u64, s: u64, reset_vt: bool) {
    if s == 0 || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return;
    }
    let cur: i32 = te_load_crash_idx(st, Ordering::Relaxed);
    let next: i32 = if cur == 0 { 1 } else { 0 };
    let dst: u64 = te_snap_at(st, next);
    te_st_u32(
        dst,
        TE_SNAP_OUT_ENC,
        te_ld_u32(s, TE_CL_OUT_ENC, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_TTY_ENC,
        te_ld_u32(s, TE_CL_TTY_ENC, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_OUT_FLAGS,
        te_ld_u32(s, TE_CL_OUT_FLAGS, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_TTY_FLAGS,
        te_ld_u32(s, TE_CL_TTY_FLAGS, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    te_st_u32(
        dst,
        TE_SNAP_RAW_HOST,
        te_ld_u32(s, TE_CL_RAW_HOST, Ordering::Relaxed),
        Ordering::Relaxed,
    );
    let vt: u32 = if reset_vt {
        0
    } else {
        te_ld_u32(st, TE_OFF_VT_RESTORED, Ordering::Relaxed)
    };
    te_st_u32(dst, TE_SNAP_VT_RESTORED, vt, Ordering::Relaxed);
    te_copy_termios(dst, TE_SNAP_ATTRS, s, TE_CL_ATTRS);
    let mut copy_len: u64 = rt_load_u64(s, TE_CL_LEN);
    let mut buf: u64 = dst.wrapping_add(TE_SNAP_INLINE);
    if copy_len > TE_CRASH_SNAP_CAP {
        let cap: u64 = te_snap_slot_cap(dst);
        if copy_len > cap {
            copy_len = cap;
        }
        let dyn_b: u64 = rt_load_u64(dst, TE_SNAP_DYN_BYTES);
        let dyn_c: u64 = rt_load_u64(dst, TE_SNAP_DYN_CAP);
        if dyn_b != 0 && dyn_c > TE_CRASH_SNAP_CAP {
            buf = dyn_b;
        }
    }
    rt_store_u64(dst, TE_SNAP_DATA, buf);
    rt_store_u64(dst, TE_SNAP_LEN, copy_len);
    if copy_len > 0 {
        te_copy_bytes(buf, 0, rt_load_u64(s, TE_CL_BYTES_PTR), 0, copy_len);
    }
    te_store_crash_idx(st, next, Ordering::SeqCst);
}

#[inline]
pub fn te_publish_snap(st: u64, s: u64) {
    te_publish_snap_ex(st, s, false);
}

pub fn te_set_vt_restored(st: u64, v: u32) {
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return;
    }
    let idx: i32 = te_load_crash_idx(st, Ordering::Relaxed);
    if (idx == 0 || idx == 1) && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
        te_st_u32(
            te_snap_at(st, idx),
            TE_SNAP_VT_RESTORED,
            v,
            Ordering::Release,
        );
    }
    te_st_u32(st, TE_OFF_VT_RESTORED, v, Ordering::Release);
}

#[inline]
pub fn te_unpublish_snap(st: u64) {
    te_store_crash_idx(st, -1, Ordering::SeqCst);
}

// ---- Write abort checks and blocking-flag / g_temp_nb coordination ----
pub fn te_write_aborted(st: u64, mode: i32) -> bool {
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
        return true;
    }
    if mode == TE_WRITE_UNBOUNDED {
        return false;
    }
    let p: i32 = te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst);
    if mode == TE_WRITE_TRANSACTION {
        return p != TE_WRITING;
    }
    p != TE_SUSPENDING || te_ld_i32(st, TE_OFF_PENDING_FATAL, Ordering::SeqCst) != 0
}

pub fn te_restore_blocking_flags_checked(
    st: u64,
    fd: i32,
    flags: i32,
    allow_terminating: bool,
) -> (i32, bool) {
    if target_os() as u8 >= 2 {
        return (0, false);
    }
    if fd < 0 {
        return (0, false);
    }
    let op: i32 = te_tty_op_enter(st);
    let ok: bool = te_no_other_tty_ops(st, op)
        && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0
        && (allow_terminating || te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst) != TE_TERMINATING);
    let mut rc: i32 = 0;
    let mut skipped: bool = false;
    if !ok {
        skipped = true;
    } else if sys::fcntl(fd, F_SETFL, flags) < 0 {
        let e: i32 = te_get_errno();
        rc = if e != 0 { e } else { libc::EIO };
    }
    te_tty_op_leave(st, op);
    (rc, skipped)
}

#[inline]
pub fn te_restore_blocking_flags(st: u64, fd: i32, flags: i32, allow_terminating: bool) -> i32 {
    te_restore_blocking_flags_checked(st, fd, flags, allow_terminating).0
}

pub fn te_fcntl_getfl_retry(fd: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return -1;
    }
    let mut tries: i32 = 0;
    while tries < 4 {
        let fl: i32 = sys::fcntl(fd, F_GETFL, 0);
        if fl >= 0 || te_get_errno() != libc::EINTR {
            return fl;
        }
        tries = tries.wrapping_add(1);
    }
    -1
}

pub fn te_restore_unowned_blocking_flags(fd: i32, flags: i32) -> i32 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    if fd < 0 {
        return 0;
    }
    let mut tries: i32 = 0;
    while tries < 16 {
        if sys::fcntl(fd, F_SETFL, flags) == 0 {
            return 0;
        }
        let e: i32 = te_get_errno();
        if e != libc::EINTR {
            return if e != 0 { e } else { libc::EIO };
        }
        tries = tries.wrapping_add(1);
    }
    libc::EINTR
}

#[inline]
pub fn te_pack_temp_nb(fd: i32, flags: i32) -> u64 {
    if fd < 0 || flags < 0 {
        return 0;
    }
    let ufd: u32 = (fd as u32).wrapping_add(1);
    if ufd == 0 {
        return 0;
    }
    ((flags as u32 as u64) << 32u64) | ufd as u64
}

pub fn te_restore_temp_nb_async(st: u64) {
    te_st_u32(st, TE_OFF_TEMP_NB_BUSY, 1, Ordering::SeqCst);
    let packed: u64 = atomic_swap_at::<u64>(st.wrapping_add(TE_OFF_TEMP_NB), 0, Ordering::SeqCst);
    if packed != 0 {
        let fd: i32 = ((packed & 0xFFFF_FFFF) as u32).wrapping_sub(1) as i32;
        let flags: i32 = ((packed >> 32u64) & 0xFFFF_FFFF) as u32 as i32;
        let _ = te_restore_unowned_blocking_flags(fd, flags);
    }
    te_st_u32(st, TE_OFF_TEMP_NB_BUSY, 0, Ordering::Release);
}

pub fn te_wait_temp_nb_idle(st: u64) {
    while te_ld_u32(st, TE_OFF_TEMP_NB_BUSY, Ordering::Acquire) != 0 {
        te_sleep_us(100);
    }
}

#[inline]
pub fn te_clear_temp_nb(st: u64) {
    if atomic_swap_at::<u64>(st.wrapping_add(TE_OFF_TEMP_NB), 0, Ordering::SeqCst) == 0 {
        te_wait_temp_nb_idle(st);
    }
}

pub fn te_release_unowned_blocking_flags(st: u64, fd: i32, flags: i32) -> i32 {
    if fd < 0 {
        return 0;
    }
    let fe: i32 = te_restore_unowned_blocking_flags(fd, flags);
    if atomic_swap_at::<u64>(st.wrapping_add(TE_OFF_TEMP_NB), 0, Ordering::SeqCst) == 0 {
        te_wait_temp_nb_idle(st);
        return 0;
    }
    fe
}

/// Sets `O_NONBLOCK` on a currently blocking `fd` under a TTY-op slot and reports
/// `(ok, shares_owned, err)`. Fails closed (`shares_owned = true`) and publishes `g_temp_nb`
/// provisionally before `F_SETFL` for `mode != TE_WRITE_UNBOUNDED` when `fd` differs from `tty`/`out`.
pub fn te_set_nonblock_check_owned(st: u64, fd: i32, flags: i32, mode: i32) -> (bool, bool, i32) {
    if target_os() as u8 >= 2 {
        return (false, true, libc::ENOSYS);
    }
    let op: i32 = te_tty_op_enter(st);
    if te_write_aborted(st, mode) {
        te_tty_op_leave(st, op);
        return (false, true, libc::EINTR);
    }
    let snap_idx: i32 = te_load_crash_idx(st, Ordering::SeqCst);
    let cur: u64 = if snap_idx == 0 || snap_idx == 1 {
        te_ld_u64(st, TE_OFF_PUBLISHED, Ordering::SeqCst)
    } else {
        0
    };
    let tty_fd: i32 = if cur != 0 {
        te_get_fd(cur, TE_CL_TTY_ENC)
    } else {
        -1
    };
    let out_fd: i32 = if cur != 0 {
        te_get_fd(cur, TE_CL_OUT_ENC)
    } else {
        -1
    };
    let mut tty_nb0: i32 = -1;
    let mut out_nb0: i32 = -1;
    let mut probe_failed: bool = false;
    let mut probe_errno: i32 = libc::EIO;
    if tty_fd >= 0 && tty_fd != fd {
        let fl: i32 = te_fcntl_getfl_retry(tty_fd);
        if fl < 0 {
            probe_failed = true;
            let e: i32 = te_get_errno();
            probe_errno = if e != 0 { e } else { libc::EIO };
        } else {
            tty_nb0 = fl & O_NONBLOCK;
        }
    }
    if !probe_failed && out_fd >= 0 && out_fd != fd && out_fd != tty_fd {
        let fl: i32 = te_fcntl_getfl_retry(out_fd);
        if fl < 0 {
            probe_failed = true;
            let e: i32 = te_get_errno();
            probe_errno = if e != 0 { e } else { libc::EIO };
        } else {
            out_nb0 = fl & O_NONBLOCK;
        }
    }
    if mode != TE_WRITE_UNBOUNDED && probe_failed {
        te_tty_op_leave(st, op);
        return (false, true, probe_errno);
    }
    let packed: u64 = if mode != TE_WRITE_UNBOUNDED && fd != tty_fd && fd != out_fd {
        te_pack_temp_nb(fd, flags)
    } else {
        0
    };
    let published_temp: bool = packed != 0;
    if published_temp {
        te_st_u64(st, TE_OFF_TEMP_NB, packed, Ordering::SeqCst);
    }
    let mut fc: i32 = -1;
    let mut fc_errno: i32 = libc::EINTR;
    let mut tries: i32 = 0;
    while tries < 4 {
        if te_write_aborted(st, mode) {
            fc = -1;
            fc_errno = libc::EINTR;
            break;
        }
        fc = sys::fcntl(fd, F_SETFL, flags | O_NONBLOCK);
        fc_errno = te_get_errno();
        if fc == 0 || fc_errno != libc::EINTR {
            break;
        }
        tries = tries.wrapping_add(1);
    }
    if fc == 0 {
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0
            || (mode != TE_WRITE_UNBOUNDED
                && te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst) == TE_TERMINATING)
        {
            let _ = te_restore_unowned_blocking_flags(fd, flags);
            if published_temp {
                te_clear_temp_nb(st);
            }
            te_tty_op_leave(st, op);
            return (false, true, libc::EINTR);
        }
        let mut shared: bool = fd == tty_fd || fd == out_fd || !published_temp;
        let mut post_failed: bool = false;
        let mut post_errno: i32 = libc::EIO;
        if !shared && tty_nb0 == 0 {
            let fl: i32 = te_fcntl_getfl_retry(tty_fd);
            if fl < 0 {
                post_failed = true;
                let e: i32 = te_get_errno();
                post_errno = if e != 0 { e } else { libc::EIO };
            } else if (fl & O_NONBLOCK) != 0 {
                shared = true;
            }
        }
        if !shared && !post_failed && out_nb0 == 0 {
            let fl: i32 = te_fcntl_getfl_retry(out_fd);
            if fl < 0 {
                post_failed = true;
                let e: i32 = te_get_errno();
                post_errno = if e != 0 { e } else { libc::EIO };
            } else if (fl & O_NONBLOCK) != 0 {
                shared = true;
            }
        }
        if post_failed {
            let _ = te_restore_unowned_blocking_flags(fd, flags);
            if published_temp {
                te_clear_temp_nb(st);
            }
            te_tty_op_leave(st, op);
            return (false, true, post_errno);
        }
        if shared && published_temp {
            te_clear_temp_nb(st);
        }
        te_tty_op_leave(st, op);
        (true, shared, 0)
    } else {
        if published_temp {
            te_clear_temp_nb(st);
        }
        te_tty_op_leave(st, op);
        (
            false,
            true,
            if fc_errno != 0 { fc_errno } else { libc::EIO },
        )
    }
}

#[inline]
pub fn te_clear_restore_flags(st: u64) {
    te_st_u32(st, TE_OFF_RESUMED, 0, Ordering::Release);
    te_st_i32(st, TE_OFF_RESUME_ERR, 0, Ordering::Release);
    te_st_u32(st, TE_OFF_VT_RESTORED, 0, Ordering::Release);
    te_st_u32(st, TE_OFF_COOKED_RESTORED, 0, Ordering::Release);
    te_st_u32(st, TE_OFF_FLAGS_RESTORED, 0, Ordering::Release);
}

pub fn te_restore_pair_flags(st: u64, s: u64, allow_terminating: bool) -> (i32, bool) {
    let tty_fd: i32 = te_get_fd(s, TE_CL_TTY_ENC);
    let tty_fl: i32 = te_ld_i32(s, TE_CL_TTY_FLAGS, Ordering::Relaxed);
    let out_fd: i32 = te_get_fd(s, TE_CL_OUT_ENC);
    let out_fl: i32 = te_ld_i32(s, TE_CL_OUT_FLAGS, Ordering::Relaxed);
    let (fe_tty, sk_tty): (i32, bool) =
        te_restore_blocking_flags_checked(st, tty_fd, tty_fl, allow_terminating);
    let (fe_out, sk_out): (i32, bool) =
        te_restore_blocking_flags_checked(st, out_fd, out_fl, allow_terminating);
    let done: bool = fe_tty == 0 && fe_out == 0 && !sk_tty && !sk_out;
    if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
        te_st_u32(
            st,
            TE_OFF_FLAGS_RESTORED,
            if done { 1 } else { 0 },
            Ordering::Release,
        );
    }
    (if fe_tty != 0 { fe_tty } else { fe_out }, done)
}

// ---- Bounded and async-crash writes ----
pub fn te_write_until(
    st: u64,
    fd: i32,
    bytes_addr: u64,
    len_in: u64,
    has_deadline: bool,
    deadline: i64,
    mode: i32,
) -> (i32, u64) {
    if target_os() as u8 >= 2 {
        return (libc::ENOSYS, 0);
    }
    if len_in == 0 {
        return (0, 0);
    }
    if has_deadline && deadline < 0 {
        return (libc::EIO, 0);
    }
    if te_write_aborted(st, mode) {
        return (libc::EINTR, 0);
    }
    let flags: i32 = sys::fcntl(fd, F_GETFL, 0);
    if flags < 0 {
        return (te_get_errno(), 0);
    }
    let changed_flags: bool = (flags & O_NONBLOCK) == 0;
    let mut shares_owned: bool = false;
    if changed_flags {
        let (ok, sh, nb_err): (bool, bool, i32) = te_set_nonblock_check_owned(st, fd, flags, mode);
        if !ok {
            return (nb_err, 0);
        }
        shares_owned = sh;
    }
    let mut err: i32 = 0;
    let mut total: u64 = 0;
    let mut left: u64 = len_in;
    let mut ptr: u64 = bytes_addr;
    let mut attempts: i32 = 0;
    while left > 0 {
        if te_write_aborted(st, mode) {
            err = libc::EINTR;
            break;
        }
        if has_deadline && attempts > 0 {
            let now: i64 = te_monotonic_ms();
            if now < 0 || now >= deadline {
                err = libc::ETIMEDOUT;
                break;
            }
        }
        let op: i32 = te_tty_op_enter(st);
        if te_write_aborted(st, mode) {
            te_tty_op_leave(st, op);
            err = libc::EINTR;
            break;
        }
        let n: i64 = sys::write_ptr(fd, te_opt_ptr(ptr), left);
        let w_errno: i32 = te_get_errno();
        te_tty_op_leave(st, op);
        attempts = attempts.wrapping_add(1);
        if n > 0 {
            let un: u64 = n as u64;
            ptr = ptr.wrapping_add(un);
            left = left.wrapping_sub(un);
            total = total.wrapping_add(un);
            continue;
        }
        if n == 0 {
            err = libc::EIO;
            break;
        }
        if w_errno != libc::EINTR && w_errno != libc::EAGAIN {
            err = w_errno;
            break;
        }
        if w_errno == libc::EINTR {
            continue;
        }
        let mut wait_ms: i32 = if mode != TE_WRITE_UNBOUNDED { 25 } else { -1 };
        if has_deadline {
            let now: i64 = te_monotonic_ms();
            if now < 0 || now >= deadline {
                err = libc::ETIMEDOUT;
                break;
            }
            let rem: i64 = deadline.wrapping_sub(now);
            if wait_ms < 0 || rem < wait_ms as i64 {
                wait_ms = if rem > TE_INT32_MAX {
                    TE_INT32_MAX as i32
                } else {
                    rem as i32
                };
            }
        }
        let mut pfd: PollFd = PollFd {
            fd,
            events: POLLOUT,
            revents: 0,
        };
        if sys::poll_one(&mut pfd, CNfds::from_u64(1), wait_ms) < 0 {
            let pe: i32 = te_get_errno();
            if pe != libc::EINTR {
                err = pe;
                break;
            }
        }
    }
    if changed_flags && mode != TE_WRITE_UNBOUNDED && (!te_write_aborted(st, mode) || !shares_owned)
    {
        let fe: i32 = if shares_owned {
            te_restore_blocking_flags(st, fd, flags, false)
        } else {
            te_release_unowned_blocking_flags(st, fd, flags)
        };
        if fe != 0 && err == 0 {
            err = fe;
        }
    }
    (err, total)
}

pub fn te_write_all_async(fd: i32, p_in: u64, left_in: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let mut p: u64 = p_in;
    let mut left: u64 = left_in;
    let mut eintr_retries: i32 = 0;
    let mut eagain_retries: i32 = 0;
    let err_mask: i16 = POLLERR | POLLHUP | TH_POLLNVAL;
    while left > 0 {
        let n: i64 = sys::write_ptr(fd, te_opt_ptr(p), left);
        if n > 0 {
            let un: u64 = n as u64;
            p = p.wrapping_add(un);
            left = left.wrapping_sub(un);
            eintr_retries = 0;
            eagain_retries = 0;
            continue;
        }
        let e: i32 = te_get_errno();
        if n < 0 && e == libc::EINTR && eintr_retries < 64 {
            eintr_retries = eintr_retries.wrapping_add(1);
            continue;
        }
        if n < 0 && e == libc::EAGAIN && eagain_retries < 8 {
            let mut pfd: PollFd = PollFd {
                fd,
                events: POLLOUT,
                revents: 0,
            };
            let pr: i32 = sys::poll_one(&mut pfd, CNfds::from_u64(1), 5);
            if pr > 0 && (pfd.revents & err_mask) != 0 {
                break;
            }
            if pr >= 0 || te_get_errno() == libc::EINTR {
                eagain_retries = eagain_retries.wrapping_add(1);
                continue;
            }
        }
        break;
    }
}

// ---- Termios cooked restoration and VT teardown ----
pub fn te_cooked_force(s: u64) {
    if target_os() as u8 >= 2 {
        return;
    }
    let tty: i32 = te_get_fd(s, TE_CL_TTY_ENC);
    if tty < 0 {
        return;
    }
    let attrs: TtyMode = te_load_termios(s, TE_CL_ATTRS);
    let mut tries: i32 = 0;
    while tries < 16 {
        if sys::tcsetattr(tty, TCSANOW, attrs) == 0 || te_get_errno() != libc::EINTR {
            break;
        }
        tries = tries.wrapping_add(1);
    }
}

pub fn te_cooked(st: u64, s: u64) -> i32 {
    if target_os() as u8 >= 2 {
        return libc::ENOSYS;
    }
    let tty: i32 = te_get_fd(s, TE_CL_TTY_ENC);
    if tty < 0 {
        return 0;
    }
    let attrs: TtyMode = te_load_termios(s, TE_CL_ATTRS);
    loop {
        let op: i32 = te_tty_op_enter(st);
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            te_tty_op_leave(st, op);
            return libc::EINTR;
        }
        let rc: i32 = sys::tcsetattr(tty, TCSANOW, attrs);
        let tc_errno: i32 = te_get_errno();
        if rc == 0 {
            let mut got: TtyMode = te_zero_termios();
            let grc: i32 = loop {
                let r: i32 = sys::tcgetattr(tty, &mut got);
                if r >= 0
                    || te_get_errno() != libc::EINTR
                    || te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0
                {
                    break r;
                }
            };
            let got_errno: i32 = te_get_errno();
            te_tty_op_leave(st, op);
            if grc < 0 {
                if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
                    return libc::EINTR;
                }
                return if got_errno != 0 { got_errno } else { libc::EIO };
            }
            return if te_termios_eq(got, attrs) {
                0
            } else {
                libc::EIO
            };
        }
        te_tty_op_leave(st, op);
        if tc_errno != libc::EINTR {
            return tc_errno;
        }
    }
}

pub fn te_restore_abnormal_tail(st: u64, s: u64, offset: u64) -> (i32, bool, bool) {
    if target_os() as u8 >= 2 {
        return (libc::ENOSYS, false, false);
    }
    let tty: i32 = te_get_fd(s, TE_CL_TTY_ENC);
    if tty >= 0 {
        let op: i32 = te_tty_op_enter(st);
        let claimed: bool = te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0;
        if !claimed {
            let _ = sys::tcflush(tty, TH_TCIFLUSH);
        }
        te_tty_op_leave(st, op);
        if claimed {
            return (libc::EINTR, false, false);
        }
    }
    let out_fd: i32 = te_get_fd(s, TE_CL_OUT_ENC);
    let raw_host: bool = te_ld_u32(s, TE_CL_RAW_HOST, Ordering::Relaxed) != 0;
    let slen: u64 = rt_load_u64(s, TE_CL_LEN);
    let sbytes: u64 = rt_load_u64(s, TE_CL_BYTES_PTR);
    let mut err: i32 = 0;
    let mut saw_epipe: bool = false;
    let mut saw_short: bool = false;
    let dl: i64 = te_deadline_after_ms(25);
    if offset == 0 && raw_host {
        let (cw, got_c): (i32, u64) = te_write_until(
            st,
            out_fd,
            st.wrapping_add(TE_OFF_OSC8_CLOSE),
            TE_OSC8_LEN,
            true,
            dl,
            TE_WRITE_UNBOUNDED,
        );
        if cw == libc::EPIPE {
            saw_epipe = true;
        }
        if got_c > 0 && got_c < TE_OSC8_LEN {
            saw_short = true;
        }
        if err == 0 {
            err = cw;
        }
    }
    if offset < slen {
        let want_b: u64 = slen.wrapping_sub(offset);
        let (wrote, got_b): (i32, u64) = te_write_until(
            st,
            out_fd,
            sbytes.wrapping_add(offset),
            want_b,
            true,
            dl,
            TE_WRITE_UNBOUNDED,
        );
        if wrote == libc::EPIPE {
            saw_epipe = true;
        }
        if got_b > 0 && got_b < want_b {
            saw_short = true;
        }
        if err == 0 {
            err = wrote;
        }
    }
    (err, saw_epipe, saw_short)
}

pub fn te_restore_ex(st: u64, s: u64, abnormal: bool) -> (i32, bool, bool) {
    if s == 0 {
        return (0, false, false);
    }
    let mut err: i32 = 0;
    let mut le: bool = false;
    let mut ls: bool = false;
    let skip_cooked: bool = te_ld_u32(st, TE_OFF_COOKED_RESTORED, Ordering::Acquire) != 0;
    let skip_vt: bool = te_ld_u32(st, TE_OFF_VT_RESTORED, Ordering::Acquire) != 0;
    if abnormal {
        if !skip_cooked {
            err = te_cooked(st, s);
            if err == 0 && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
                te_st_u32(st, TE_OFF_COOKED_RESTORED, 1, Ordering::Release);
            }
        }
        if !skip_vt {
            let (tw, te_p, ts_p): (i32, bool, bool) = te_restore_abnormal_tail(st, s, 0);
            le = te_p;
            ls = ts_p;
            if tw == 0 && !le && !ls {
                te_set_vt_restored(st, 1);
            }
            if err == 0 {
                err = tw;
            }
        }
    } else {
        let mut done: u64 = 0;
        let out_fd: i32 = te_get_fd(s, TE_CL_OUT_ENC);
        let slen: u64 = rt_load_u64(s, TE_CL_LEN);
        let sbytes: u64 = rt_load_u64(s, TE_CL_BYTES_PTR);
        if !skip_vt {
            let dl: i64 = te_deadline_after_ms(if slen > 256 { 1000 } else { 250 });
            let (we, wd): (i32, u64) =
                te_write_until(st, out_fd, sbytes, slen, true, dl, TE_WRITE_TRANSACTION);
            err = we;
            done = wd;
            if err == libc::EPIPE {
                le = true;
            }
            if done > 0 && done < slen {
                ls = true;
            }
            if err == 0 && !le && !ls && done == slen {
                te_set_vt_restored(st, 1);
            }
        }
        if te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) != 0 {
            return (if err != 0 { err } else { libc::EINTR }, le, ls);
        }
        let mut rc: i32 = 0;
        if !skip_cooked {
            rc = te_cooked(st, s);
            if rc == 0 && te_ld_u32(st, TE_OFF_CRASH_CLAIMED, Ordering::SeqCst) == 0 {
                te_st_u32(st, TE_OFF_COOKED_RESTORED, 1, Ordering::Release);
            }
        }
        if !skip_vt && err == libc::EINTR && te_ld_i32(st, TE_OFF_PHASE, Ordering::SeqCst) > 0 {
            err = rc;
            let (tw, te_p, ts_p): (i32, bool, bool) = te_restore_abnormal_tail(st, s, done);
            if te_p {
                le = true;
            }
            if ts_p {
                ls = true;
            }
            if tw == 0 && !te_p && !ts_p {
                te_set_vt_restored(st, 1);
            }
            if err == 0 {
                err = tw;
            }
        } else if err == 0 {
            err = rc;
        }
    }
    let (fe, _): (i32, bool) = te_restore_pair_flags(st, s, abnormal);
    if fe != 0 && err == 0 {
        err = fe;
    }
    (err, le, ls)
}

#[inline]
pub fn te_restore(st: u64, s: u64, abnormal: bool) -> i32 {
    te_restore_ex(st, s, abnormal).0
}

pub fn te_replay_resume_bytes(st: u64, s: u64, mode: i32) -> (i32, bool) {
    let mut wrote_any: bool = false;
    let out_fd: i32 = te_get_fd(s, TE_CL_OUT_ENC);
    let on_bytes: u64 = rt_load_u64(s, TE_CL_ON_BYTES);
    let on_len: u64 = rt_load_u64(s, TE_CL_ON_LEN);
    if on_bytes != 0 && on_len > 0 {
        let dl: i64 = te_deadline_after_ms(if on_len > 256 { 150 } else { 25 });
        let (err, wrote): (i32, u64) = te_write_until(st, out_fd, on_bytes, on_len, true, dl, mode);
        if wrote > 0 {
            wrote_any = true;
        }
        if err != 0 {
            return (err, wrote_any);
        }
    }
    let mut i: u64 = 0;
    while i < TE_PROP_SLOTS {
        let plen: u64 = rt_load_u64(s, TE_CL_PROP_LEN.wrapping_add(i.wrapping_mul(8)));
        if plen > 0 {
            let dl: i64 = te_deadline_after_ms(25);
            let paddr: u64 = s
                .wrapping_add(TE_CL_PROP_BYTES)
                .wrapping_add(i.wrapping_mul(TE_PROP_CAP));
            let (err, wrote): (i32, u64) = te_write_until(st, out_fd, paddr, plen, true, dl, mode);
            if wrote > 0 {
                wrote_any = true;
            }
            if err != 0 {
                return (err, wrote_any);
            }
        }
        i = i.wrapping_add(1);
    }
    let pal_bytes: u64 = rt_load_u64(s, TE_CL_PAL_BYTES);
    let pal_len: u64 = rt_load_u64(s, TE_CL_PAL_LEN);
    if pal_bytes != 0 && pal_len > 0 {
        let dl: i64 = te_deadline_after_ms(150);
        let (err, wrote): (i32, u64) =
            te_write_until(st, out_fd, pal_bytes, pal_len, true, dl, mode);
        if wrote > 0 {
            wrote_any = true;
        }
        if err != 0 {
            return (err, wrote_any);
        }
    }
    (0, wrote_any)
}
