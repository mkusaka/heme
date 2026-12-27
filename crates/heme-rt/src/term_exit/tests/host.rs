//! Translated from `std/rt/term_exit/host_tests.blood`.
use super::support::*;
use crate::term_exit::*;
use crate::testing::AnyError;
use std::ops::ControlFlow;

pub fn th_test_alloc_zeroed() -> u64 {
    let base: u64 = rt_alloc_host(TH_STATE_BYTES);
    assert!(base != 0);
    {
        let mut off: u64 = 0;
        loop {
            if off >= TH_STATE_BYTES {
                break;
            }
            rt_store_u64(base, off, 0);
            {
                off = off + 8;
                continue;
            };
        }
    }
    base
}

#[test]
fn rtroot_line_7_packs_root_wsa_init_at_476_and_root_term_state_at_496() {
    rt::testing::check(|| {
        assert_eq!(std::mem::size_of::<RtRoot>() as u64, 1024);
        assert_eq!(ROOT_WIN_NT_STATE, 472);
        assert!(ROOT_WSA_INIT == 476 && (ROOT_WSA_INIT & 3) == 0);
        assert!(ROOT_WSA_INIT + 4 <= ROOT_WIN_NT_CREATE_FILE);
        assert!(ROOT_TERM_STATE == 496 && (ROOT_TERM_STATE & 7) == 0);
        assert!(ROOT_WIN_NT_STATUS_FN + 8 <= ROOT_TERM_STATE);
        assert!(ROOT_TERM_STATE + 8 <= ROOT_WIN_FLS_IDX);
        assert!(ROOT_WIN_FLS_IDX + 8 <= ROOT_SLAB_L1);
        assert_eq!((ROOT_TERM_STATE >> 6u64), 7);
        Ok(())
    });
}

#[test]
fn term_host_state_layout_separates_atomics_fits_4096_bytes_and_aligns_sigaction_slots() {
    rt::testing::check(|| {
        assert_eq!(TH_STATE_BYTES, 4096);
        assert!(TH_OFF_EXTRA_WATCHED + 4 <= TH_OFF_WAKE_W);
        assert_eq!((TH_OFF_WAKE_W & 63), 0);
        assert_eq!((TH_OFF_WAKE_W & 3), 0);
        assert_eq!((TH_OFF_WINCH_IN_FLIGHT & 3), 0);
        assert_eq!((TH_OFF_USER_WAKE_W & 3), 0);
        assert_eq!((TH_OFF_USER_WAKE_IN_FLIGHT & 3), 0);
        assert_eq!((TH_OFF_USER_WAKE_PENDING & 3), 0);
        assert_eq!((TH_OFF_USER_WAKE_GEN & 7), 0);
        assert_eq!((TH_OFF_USER_WAKE_NEXT_GEN & 7), 0);
        assert_eq!((TH_OFF_WINCH_BEFORE & 7), 0);
        assert_eq!(TH_WAKE_CLOSED, 0);
        assert_eq!((TH_OFF_USER_WAKE_STATE & 3), 0);
        assert_eq!((TH_OFF_USER_WAKE_CLOSE_W & 3), 0);
        assert!(TH_OFF_USER_WAKE_NEXT_GEN + 8 <= TH_OFF_USER_WAKE_STATE);
        assert!(TH_OFF_USER_WAKE_STATE + 4 <= TH_OFF_USER_WAKE_CLOSE_W);
        assert!(TH_OFF_USER_WAKE_CLOSE_W + 4 <= TH_OFF_WINCH_BEFORE);
        assert_eq!((TH_OFF_WAKE_STATE & 3), 0);
        assert!(TH_OFF_USER_WAKE_CLOSE_W + 4 <= TH_OFF_WAKE_STATE);
        assert!(TH_OFF_WAKE_STATE + 4 <= TH_OFF_WINCH_BEFORE);
        assert!((std::mem::size_of::<DarwinSigaction>() as u64) <= TH_WINCH_BEFORE_CAP);
        assert_eq!(
            std::mem::size_of::<LinuxSigaction>() as u64,
            TH_WINCH_BEFORE_CAP
        );
        assert!(TH_OFF_WINCH_BEFORE + TH_WINCH_BEFORE_CAP <= TH_STATE_BYTES);
        Ok(())
    });
}

#[test]
fn term_host_fd_encoding_winsize_unpacking_timeout_rounding_and_generation_wrap() {
    rt::testing::check(|| {
        assert!(th_encode_fd(-1) == 0 && th_decode_fd(0) == -1);
        assert_eq!(th_encode_fd(-99), 0);
        assert!(th_encode_fd(0) == 1 && th_decode_fd(1) == 0);
        assert!(th_encode_fd(7) == 8 && th_decode_fd(8) == 7);
        assert_eq!(th_encode_fd(2147483647), 2147483648);
        assert_eq!(th_decode_fd(2147483648), 2147483647);
        // struct winsize: word 0 = (ws_col << 16) | ws_row, word 1 = (ws_ypixel << 16) | ws_xpixel.
        let mut raw_ws: SockValue = SockValue { bytes: [0u8; 128] };
        SockValue::put_u32_le(&mut raw_ws, 0, (132u32 << 16u32) | 43);
        SockValue::put_u32_le(&mut raw_ws, 4, (480u32 << 16u32) | 960);
        assert!(
            th_unpack_winsize(raw_ws)
                == (Winsize {
                    rows: 43,
                    cols: 132,
                    x_pixels: 960,
                    y_pixels: 480
                })
        );
        let zero_ws: SockValue = SockValue { bytes: [0u8; 128] };
        assert!(
            th_unpack_winsize(zero_ws)
                == (Winsize {
                    rows: 0,
                    cols: 0,
                    x_pixels: 0,
                    y_pixels: 0
                })
        );
        assert_eq!(th_ns_to_poll_ms(-1), -1);
        assert_eq!(th_ns_to_poll_ms(-500), -1);
        assert_eq!(th_ns_to_poll_ms(0), 0);
        assert_eq!(th_ns_to_poll_ms(1), 1);
        assert_eq!(th_ns_to_poll_ms(1_000_000), 1);
        assert_eq!(th_ns_to_poll_ms(1_000_001), 2);
        assert_eq!(th_ns_to_poll_ms(0x7fff_ffff_ffff_ffff), 2147483647);
        assert_eq!(th_next_gen(0), 1);
        assert_eq!(th_next_gen(41), 42);
        assert_eq!(th_next_gen(TH_INT64_MAX_U64), 1);
        assert_eq!(th_next_gen(0xFFFF_FFFF_FFFF_FFFF), 1);
        Ok(())
    });
}

#[test]
fn bionic_sigaction_words_carry_every_field_and_decode_past_stale_padding() {
    rt::testing::check(|| {
        let mut mask: [u64; 16] = [0u64; 16];
        mask[0] = 0x8000_0000_0000_0800;
        // SA_RESTORER | SA_RESTART | SA_RESETHAND: the top bit makes `sa_flags` negative.
        let flags = 0x9400_0000u32 as i32;
        let act = LinuxSigaction {
            handler: SIG_IGN,
            mask,
            flags,
            pad: 0,
            restorer: 0x7000_1000,
        };
        let words = to_bionic_sigaction(act);
        assert_eq!(words.handler, 0x9400_0000);
        assert_eq!(words.mask[0], SIG_IGN);
        assert_eq!(words.mask[1], mask[0]);
        assert_eq!(words.mask[2], act.restorer);
        // Bionic writes 4 bytes of flags and 32 bytes in all, so the rest keeps the caller's bytes.
        let mut raw = words;
        raw.handler = 0xdead_beef_9400_0000;
        raw.mask[3] = 7;
        raw.flags = LINUX_SA_PROBE_SENTINEL;
        raw.pad = 7;
        let back = from_bionic_sigaction(raw);
        assert_eq!(back.handler, act.handler);
        assert!(back.mask == act.mask);
        assert_eq!(back.flags, act.flags);
        assert_eq!(back.restorer, act.restorer);
        assert_eq!(back.pad, 0);
        Ok(())
    });
}

pub fn run_sigaction_core_collision_checks() {
    let zero = te_empty_linux_sa();
    // Pre-5.12 arm64 kernels can retain unknown sa_flags bits, so a preexisting action on
    // glibc/musl can legitimately have sa_flags == -1. The SIGKILL probe still sees 0, caches
    // LINUX_SA_ABI_GLIBC, and keeps glibc/musl decoding verbatim instead of decoding as Bionic.
    let mut all_bits_mask: [u64; 16] = [0u64; 16];
    all_bits_mask[0] = 0x1234_5678;
    let preexisting = LinuxSigaction {
        handler: 0x4000_2000,
        mask: all_bits_mask,
        flags: -1,
        pad: 0,
        restorer: 0x7000_3000,
    };
    let want = LinuxSigaction {
        handler: SIG_IGN,
        mask: all_bits_mask,
        flags: TH_SA_RESTART,
        pad: 0,
        restorer: 0,
    };
    let mut glibc_cache: u32 = LINUX_SA_ABI_UNKNOWN;
    let mut glibc_probes: u64 = 0;
    let mut seen_glibc_act = zero;
    let mut got_glibc = zero;
    assert_eq!(
        linux_sigaction_core(
            &mut glibc_cache,
            SIGUSR1,
            Some(want),
            &mut got_glibc,
            |sig, act, old| {
                if sig == SIGKILL {
                    assert!(matches!(act, None));
                    glibc_probes = glibc_probes + 1;
                    *old = zero;
                    return 0;
                }
                assert_eq!(sig, SIGUSR1);
                if let Some(a) = act {
                    seen_glibc_act = a;
                }
                *old = preexisting;
                0
            }
        ),
        0
    );
    assert!(glibc_cache == LINUX_SA_ABI_GLIBC && glibc_probes == 1);
    assert!(seen_glibc_act.handler == SIG_IGN && seen_glibc_act.flags == TH_SA_RESTART);
    assert_eq!(got_glibc.handler, preexisting.handler);
    assert_eq!(got_glibc.mask[0], preexisting.mask[0]);
    assert_eq!(got_glibc.flags, -1);
    assert_eq!(got_glibc.restorer, preexisting.restorer);
    // Second call uses the cached ABI without re-probing SIGKILL.
    let mut got_glibc2 = zero;
    assert_eq!(
        linux_sigaction_core(
            &mut glibc_cache,
            SIGUSR1,
            None,
            &mut got_glibc2,
            |sig, act, old| {
                assert!(sig == SIGUSR1 && matches!(act, None));
                *old = preexisting;
                0
            }
        ),
        0
    );
    assert!(got_glibc2.flags == -1 && glibc_probes == 1);
    // Bionic writes only the leading 32 bytes, leaving byte 136 (flags) at LINUX_SA_PROBE_SENTINEL.
    let mut bionic_cache: u32 = LINUX_SA_ABI_UNKNOWN;
    let mut bionic_probes: u64 = 0;
    let mut seen_bionic_act = zero;
    let mut got_bionic = zero;
    let prev_bionic = LinuxSigaction {
        handler: 0x5000_1000,
        mask: all_bits_mask,
        flags: 0x9400_0000u32 as i32,
        pad: 0,
        restorer: 0x7000_9000,
    };
    let prev_words = to_bionic_sigaction(prev_bionic);
    assert_eq!(
        linux_sigaction_core(
            &mut bionic_cache,
            SIGUSR1,
            Some(want),
            &mut got_bionic,
            |sig, act, old| {
                if sig == SIGKILL {
                    assert!(matches!(act, None));
                    bionic_probes = bionic_probes + 1;
                    old.handler = 0;
                    old.mask[0] = 0;
                    old.mask[1] = 0;
                    old.mask[2] = 0;
                    return 0;
                }
                assert_eq!(sig, SIGUSR1);
                if let Some(a) = act {
                    seen_bionic_act = a;
                }
                old.handler = 0xdead_beef_0000_0000 | (prev_words.handler & 0xffff_ffff);
                old.mask[0] = prev_words.mask[0];
                old.mask[1] = prev_words.mask[1];
                old.mask[2] = prev_words.mask[2];
                0
            }
        ),
        0
    );
    assert!(bionic_cache == LINUX_SA_ABI_BIONIC && bionic_probes == 1);
    assert_eq!(seen_bionic_act.handler, TH_SA_RESTART as u32 as u64);
    assert_eq!(seen_bionic_act.mask[0], SIG_IGN);
    assert_eq!(seen_bionic_act.mask[1], all_bits_mask[0]);
    assert_eq!(got_bionic.handler, prev_bionic.handler);
    assert_eq!(got_bionic.mask[0], prev_bionic.mask[0]);
    assert_eq!(got_bionic.flags, prev_bionic.flags);
    assert_eq!(got_bionic.restorer, prev_bionic.restorer);
    // Probe failure fails closed: returns -1, leaves cache unset, and never invokes the target call.
    let mut fail_cache: u32 = LINUX_SA_ABI_UNKNOWN;
    let mut target_calls: u64 = 0;
    let mut fail_old = zero;
    assert_eq!(
        linux_sigaction_core(
            &mut fail_cache,
            SIGUSR1,
            Some(want),
            &mut fail_old,
            |sig, _act, _old| {
                if sig == SIGKILL {
                    return -1;
                }
                target_calls = target_calls + 1;
                0
            }
        ),
        -1
    );
    assert!(fail_cache == LINUX_SA_ABI_UNKNOWN && target_calls == 0);
}

#[test]
fn sigkill_abi_probe_separates_bionic_from_glibc_musl_even_when_a_target_signal_has_sa_flags_1() {
    rt::testing::check(|| {
        run_sigaction_core_collision_checks();
        Ok(())
    });
}

#[test]
fn linux_sigaction_errno_queries_swaps_and_refuses_actions_with_the_kernel_s_own_answers() {
    rt::testing::check(|| {
        if !linux() {
            return Ok(());
        }
        let none = te_empty_linux_sa();
        let mut orig = none;
        let mut mask: [u64; 16] = [0u64; 16];
        mask[0] = te_sig_bit(SIGUSR2);
        let act = LinuxSigaction {
            handler: SIG_IGN,
            mask,
            flags: TH_SA_RESTART,
            pad: 0,
            restorer: 0,
        };
        assert_eq!(linux_sigaction_errno(SIGUSR1, Some(act), &mut orig), 0);
        let result: Result<_, AnyError> = (|| {
            let abi = atomic_load_at::<u32>(root_at(ROOT_LINUX_SIGACTION_ABI), Ordering::Acquire);
            assert!((abi == LINUX_SA_ABI_GLIBC || abi == LINUX_SA_ABI_BIONIC));
            let mut cur = none;
            assert_eq!(linux_sigaction_errno(SIGUSR1, None, &mut cur), 0);
            assert_eq!(cur.handler, SIG_IGN);
            assert_eq!(cur.mask[0], mask[0]);
            assert_eq!((cur.flags & TH_SA_RESTART), TH_SA_RESTART);
            let mut cur_safe = none;
            assert_eq!(
                { linux_sigaction_signal_safe(SIGUSR1, None, &mut cur_safe) },
                0
            );
            assert!(cur_safe.handler == cur.handler && cur_safe.mask[0] == cur.mask[0]);
            assert!(cur_safe.flags == cur.flags && cur_safe.restorer == cur.restorer);
            let mut prev = none;
            assert_eq!(linux_sigaction_errno(SIGUSR1, Some(none), &mut prev), 0);
            assert_eq!(prev.handler, SIG_IGN);
            assert_eq!(prev.mask[0], mask[0]);
            assert_eq!(prev.flags, cur.flags);
            let mut dummy = none;
            assert_eq!(
                linux_sigaction_errno(SIGKILL, Some(act), &mut dummy),
                libc::EINVAL
            );
            Ok(())
        })();
        {
            let mut dummy = none;
            let _ = linux_sigaction_errno(SIGUSR1, Some(orig), &mut dummy);
        }
        result
    });
}

pub fn linux_sa_eq(a: LinuxSigaction, b: LinuxSigaction) -> bool {
    a.handler == b.handler
        && a.mask == b.mask
        && a.flags == b.flags
        && a.pad == b.pad
        && a.restorer == b.restorer
}

#[test]
fn signal_safe_sigaction_helpers_match_linux_sigaction_blood_and_query_live_on_linux() {
    rt::testing::check(|| {
        let probe = te_linux_sigaction_probe_buf();
        assert!(linux_sa_eq(probe, linux_sigaction_probe_buf()));
        assert_eq!(
            te_linux_sigaction_abi_tag(probe),
            linux_sigaction_abi_tag(probe)
        );
        let zero = te_empty_linux_sa();
        assert_eq!(
            te_linux_sigaction_abi_tag(zero),
            linux_sigaction_abi_tag(zero)
        );
        let mut mask: [u64; 16] = [0u64; 16];
        mask[0] = 0x8000_0000_0000_0800;
        let flags = 0x9400_0000u32 as i32;
        let act = LinuxSigaction {
            handler: SIG_IGN,
            mask,
            flags,
            pad: 0,
            restorer: 0x7000_1000,
        };
        assert!(
            matches!(te_linux_sigaction_encode(false, None), None)
                && matches!(linux_sigaction_encode(false, None), None)
        );
        assert!(
            matches!(te_linux_sigaction_encode(true, None), None)
                && matches!(linux_sigaction_encode(true, None), None)
        );
        let (Some(te_g), Some(std_g)) = (
            te_linux_sigaction_encode(false, Some(act)),
            linux_sigaction_encode(false, Some(act)),
        ) else {
            assert!(false);
            return Ok(());
        };
        assert!(linux_sa_eq(te_g, std_g));
        let (Some(te_b), Some(std_b)) = (
            te_linux_sigaction_encode(true, Some(act)),
            linux_sigaction_encode(true, Some(act)),
        ) else {
            assert!(false);
            return Ok(());
        };
        assert!(linux_sa_eq(te_b, std_b));
        let mut raw = te_b;
        raw.handler = 0xdead_beef_9400_0000;
        raw.mask[3] = 7;
        raw.flags = LINUX_SA_PROBE_SENTINEL;
        raw.pad = 7;
        assert!(linux_sa_eq(
            te_linux_sigaction_decode(false, raw),
            linux_sigaction_decode(false, raw)
        ));
        assert!(linux_sa_eq(
            te_linux_sigaction_decode(true, raw),
            linux_sigaction_decode(true, raw)
        ));
        if !linux() {
            if target_os() as u8 == 1 {
                let mut out = zero;
                assert_eq!({ linux_sigaction_signal_safe(SIGKILL, None, &mut out) }, -1);
            }
            return Ok(());
        }
        let mut cur_normal = zero;
        let mut cur_safe = zero;
        assert_eq!(linux_sigaction_errno(SIGKILL, None, &mut cur_normal), 0);
        assert_eq!(
            { linux_sigaction_signal_safe(SIGKILL, None, &mut cur_safe) },
            0
        );
        assert!(cur_safe.handler == SIG_DFL && cur_safe.flags == 0);
        assert!(cur_safe.handler == cur_normal.handler && cur_safe.mask[0] == cur_normal.mask[0]);
        assert!(cur_safe.flags == cur_normal.flags && cur_safe.restorer == cur_normal.restorer);
        Ok(())
    });
}

#[test]
fn term_host_poll_batch_deduplicates_extra_fd_and_sigaction_storage_round_trips() {
    rt::testing::check(|| {
        let mut b0: PollBatch = th_empty_poll_batch();
        let mut bits0: [i32; 4] = [0i32; 4];
        let n0: u64 = th_fill_poll_batch(3, 9, 5, 7, &mut b0, &mut bits0);
        assert_eq!(n0, 4);
        assert!(b0.items[0].fd == 3 && bits0[0] == TH_BIT_INPUT);
        assert!(b0.items[1].fd == 5 && bits0[1] == TH_BIT_RESIZE);
        assert!(b0.items[2].fd == 7 && bits0[2] == TH_BIT_WAKE);
        assert!(b0.items[3].fd == 9 && bits0[3] == TH_BIT_EXTRA);
        let mut b1: PollBatch = th_empty_poll_batch();
        let mut bits1: [i32; 4] = [0i32; 4];
        assert_eq!(th_fill_poll_batch(3, 3, 5, 7, &mut b1, &mut bits1), 3);
        assert_eq!(th_fill_poll_batch(3, 5, 5, 7, &mut b1, &mut bits1), 3);
        assert_eq!(th_fill_poll_batch(3, 7, 5, 7, &mut b1, &mut bits1), 3);
        assert_eq!(th_fill_poll_batch(-1, -1, -1, -1, &mut b1, &mut bits1), 0);
        let base: u64 = th_test_alloc_zeroed();
        let result: Result<_, AnyError> = (|| {
            assert_eq!(th_get_fd(base, TH_OFF_WAKE_R), -1);
            assert_eq!(th_get_fd(base, TH_OFF_USER_WAKE_R), -1);
            assert_eq!(th_get_fd(base, TH_OFF_KQ), -1);
            let d_in: DarwinSigaction = DarwinSigaction {
                handler: 0x1234_5678,
                mask: 0x1004,
                flags: 2,
            };
            th_save_darwin_sigaction(base, d_in);
            let d_out: DarwinSigaction = th_load_darwin_sigaction(base);
            assert!(
                d_out.handler == d_in.handler
                    && d_out.mask == d_in.mask
                    && d_out.flags == d_in.flags
            );
            let mut l_mask: [u64; 16] = [0u64; 16];
            l_mask[0] = 0xDEAD_BEEF;
            l_mask[15] = 0xCAFE_BABE;
            let l_in: LinuxSigaction = LinuxSigaction {
                handler: 0x89AB_CDEF_0123,
                mask: l_mask,
                flags: 0x1000_0000,
                pad: 0,
                restorer: 0x5555_6666,
            };
            th_save_linux_sigaction(base, l_in);
            let l_out: LinuxSigaction = th_load_linux_sigaction(base);
            assert!(
                l_out.handler == l_in.handler
                    && l_out.mask[0] == l_mask[0]
                    && l_out.mask[15] == l_mask[15]
            );
            assert!(l_out.flags == l_in.flags && l_out.restorer == l_in.restorer);
            th_set_fd(base, TH_OFF_KQ, 11);
            th_set_fd(base, TH_OFF_WATCHED, 12);
            th_reset_kq_fields(base);
            assert!(th_get_fd(base, TH_OFF_KQ) == -1 && th_get_fd(base, TH_OFF_WATCHED) == -1);
            Ok(())
        })();
        rt_free_host(base);
        result
    });
}

#[test]
fn term_host_wake_is_a_no_op_before_init_and_wake_open_close_poll_winsize_behave() {
    rt::testing::check(|| {
        let inert: TermWakeHandle = TermWakeHandle::inert();
        assert!(!TermWakeHandle::is_valid(inert));
        assert_eq!(TermWakeHandle::to_u64(inert), 0);
        let inert_rc: i32 = { th_wake(0) };
        assert_eq!(inert_rc, 0);
        let ok: bool = {
            let is_posix: bool = (target_os() as u8) < 2;
            let poll_rc: i32 = term_poll(-1, 0, 1);
            let ws_err: i32 = match 'try_1: {
                let _ = match term_winsize(-1) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(0)
            } {
                Ok(v) => v,
                Err(Errno { code }) => code,
            };
            let leave_rc: i32 = term_leave(-1);
            let (h1, e1) = term_wake_open();
            let (h_dup, e_dup) = term_wake_open();
            let g1: u64 = TermWakeHandle::to_u64(h1);
            let w1: i32 = if e1 == 0 { th_wake(g1) } else { 0 };
            let c1: i32 = term_wake_close();
            let c2: i32 = term_wake_close();
            // Stale handle after close is a harmless no-op.
            let w_stale: i32 = th_wake(g1);
            let (h2, e2) = term_wake_open();
            let w_stale_new: i32 = th_wake(g1);
            let c3: i32 = term_wake_close();
            if is_posix {
                poll_rc == 0
                    && ws_err == libc::EBADF
                    && leave_rc == 0
                    && e1 == 0
                    && TermWakeHandle::is_valid(h1)
                    && e_dup == -libc::EBUSY
                    && !TermWakeHandle::is_valid(h_dup)
                    && w1 == 0
                    && c1 == 0
                    && c2 == 0
                    && w_stale == 0
                    && w_stale_new == 0
                    && e2 == 0
                    && TermWakeHandle::is_valid(h2)
                    && h2 != h1
                    && c3 == 0
                    && th_get_state() != 0
            } else {
                let expected_ws = if matches!(target_os(), Os::Windows) {
                    libc::EBADF
                } else {
                    libc::ENOSYS
                };
                poll_rc == -libc::ENOSYS
                    && ws_err == expected_ws
                    && leave_rc == 0
                    && e1 == -libc::ENOSYS
                    && !TermWakeHandle::is_valid(h1)
                    && c1 == 0
            }
        };
        assert!(ok);
        Ok(())
    });
}

pub struct ThStubExitBridge;
impl ThStubExitBridge {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        TERM_EXIT_BRIDGE.provide(layer)
    }
}
impl TermExitBridge for ThStubExitBridge {
    fn enter_raw(&self, _input: i32, _output: i32) -> i32 {
        0
    }
    fn abort_enter(&self) -> i32 {
        7
    }
    fn write_owned_once(&self, _fd: i32, buf: &[u8]) -> (i64, i32) {
        (buf.len() as u64 as i64, 1)
    }
    fn read_owned_once(&self, _fd: i32, buf: &mut [u8]) -> (i64, i32) {
        if !buf.is_empty() {
            buf[0] = 0x5A;
        }
        (1, 1)
    }
}

#[test]
fn term_host_termexitbridge_dispatches_without_exit_c_linkage() {
    rt::testing::check(|| {
        let ok: bool = {
            let _layer_1 = ThStubExitBridge::provide();

            let ab: i32 = term_abort();
            let wr: i64 = term_write_once(1, b"ok");
            let mut buf: [u8; 2] = [0u8; 2];
            let rd: i64 = term_read_once(0, &mut buf[..]);
            if (target_os() as u8) < 2 {
                ab == 7 && wr == 2 && rd == 1 && buf[0] == 0x5A
            } else {
                ab == 0 && wr == -(libc::ENOSYS as i64) && rd == -(libc::ENOSYS as i64)
            }
        };
        assert!(ok);
        Ok(())
    });
}

pub fn th_test_fd_open(fd: i32) -> bool {
    if fd < 0 || target_os() as u8 >= 2 {
        return false;
    }
    let open: bool = match 'try_1: {
        let _ = match sys::libc_fcntl(fd, TH_F_GETFD, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code != libc::EBADF,
    };
    open
}

pub fn th_test_count_open_fds() -> u64 {
    if target_os() as u8 >= 2 {
        return 0;
    }
    let mut n: u64 = 0;
    for fd in 0i32..1024 {
        if th_test_fd_open(fd) {
            n += 1;
        }
    }
    n
}

// Shared scratch offsets for the concurrent wake-pipe test (`th_test_alloc_zeroed()`).
pub const TH_T_ARR: u64 = 0;

pub const TH_T_GO: u64 = 8;

pub const TH_T_WINS: u64 = 16;

pub const TH_T_BUSYS: u64 = 24;

pub const TH_T_BAD: u64 = 32;

pub const TH_T_WIN_GEN: u64 = 40;

pub const TH_T_ABORT: u64 = 48;

pub const TH_T_LAST_GEN: u64 = 56;

pub const TH_T_BAD_B: u64 = 64;

pub const TH_T_ROUNDS: u64 = 72;

pub const TH_T_READY: u64 = 80;

pub const TH_T_BASE: u64 = 88;

pub const TH_T_TIDS: u64 = 96;

pub const TH_T_SLOT: u64 = 128;

pub const TH_T_TIMEOUT_NS: u64 = 10_000_000_000;

pub fn th_test_wait_ge(st: u64, off: u64, want: u32) -> bool {
    let start: u64 = monotonic_ns();
    loop {
        if atomic_load_at::<u32>(st + TH_T_ABORT, Ordering::Acquire) != 0 {
            return false;
        }
        if atomic_load_at::<u32>(st + off, Ordering::Acquire) >= want {
            return true;
        }
        if monotonic_ns().wrapping_sub(start) >= TH_T_TIMEOUT_NS {
            atomic_store_at::<u32>(st + TH_T_ABORT, 1, Ordering::Release);
            return false;
        }
        if (target_os() as u8) < 2 {
            let _ = sys::yield_now();
        }
    }
}

/// Raw POSIX pthread worker for the barrier phase: unlike `PoolTasks`, `ThreadSys.create`
/// reports the exact count of live OS threads created and never queues or runs a job inline.
pub fn th_test_wake_pthread_entry(st: u64) -> u64 {
    if st == 0 || target_os() as u8 >= 2 {
        return 0;
    }
    {
        if !th_test_wait_ge(st, TH_T_READY, 1) {
            return 0;
        }
        let rounds: u32 = atomic_load_at::<u32>(st.wrapping_add(TH_T_ROUNDS), Ordering::Acquire);
        for r in 0u32..rounds {
            let open_step: u32 = r.wrapping_mul(2).wrapping_add(1);
            let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_ARR), 1, Ordering::AcqRel);
            if !th_test_wait_ge(st, TH_T_GO, open_step) {
                break;
            }
            let (h, e) = term_wake_open();
            if e == 0 && TermWakeHandle::is_valid(h) {
                let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_WINS), 1, Ordering::AcqRel);
                atomic_store_at::<u64>(
                    st.wrapping_add(TH_T_WIN_GEN),
                    TermWakeHandle::to_u64(h),
                    Ordering::Release,
                );
            } else if e == libc::EBUSY.wrapping_neg() && !TermWakeHandle::is_valid(h) {
                let _ =
                    atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_BUSYS), 1, Ordering::AcqRel);
            } else {
                let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_BAD), 1, Ordering::AcqRel);
            }
            let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_ARR), 1, Ordering::AcqRel);
            if !th_test_wait_ge(st, TH_T_GO, open_step.wrapping_add(1)) {
                break;
            }
            if term_wake_close() != 0 {
                let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_BAD), 1, Ordering::AcqRel);
            }
            let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_ARR), 1, Ordering::AcqRel);
        }
    }
    0
}

pub fn th_test_storm_opener(st: u64, iters: u32) {
    for _ in 0u32..iters {
        let (h, e) = term_wake_open();
        if e == 0 && TermWakeHandle::is_valid(h) {
            atomic_store_at::<u64>(
                st + TH_T_LAST_GEN,
                TermWakeHandle::to_u64(h),
                Ordering::Release,
            );
        } else if e != -libc::EBUSY || TermWakeHandle::is_valid(h) {
            let _ = atomic_fetch_add_at::<u32>(st + TH_T_BAD_B, 1, Ordering::AcqRel);
        }
    }
}

pub fn th_test_storm_closer(st: u64, iters: u32) {
    for _ in 0u32..iters {
        if term_wake_close() != 0 {
            let _ = atomic_fetch_add_at::<u32>(st + TH_T_BAD_B, 1, Ordering::AcqRel);
        }
    }
}

pub fn th_test_storm_waker(st: u64, iters: u32) {
    for _ in 0u32..iters {
        let _ = th_wake(atomic_load_at::<u64>(st + TH_T_LAST_GEN, Ordering::Acquire));
    }
}

pub fn th_test_read_one_wake(rfd: i32) -> bool {
    if target_os() as u8 >= 2 {
        return false;
    }
    let mut byte: [u8; 1] = [0u8; 1];
    loop {
        let n: i64 = sys::read_raw(rfd, &mut byte[..]);
        if n == 1 {
            break byte[0] == 1;
        }
        if n < 0 && th_read_errno() == libc::EINTR {
            continue;
        }
        break false;
    }
}

#[test]
fn term_wake_open_and_term_wake_close_serialize_concurrent_libc_callers_and_recover_aborted_closes_b994()
 {
    rt::testing::check(|| {
        if target_os() as u8 >= 2 || fibers_active() {
            return Ok(());
        }
        let st: u64 = th_test_alloc_zeroed();
        let result: Result<_, AnyError> = (|| {
            let ok: bool = {
                if false {
                    let _ = th_test_wake_pthread_entry(0);
                }
                // Warm up state mapping and PoolTasks, and ensure any prior wake pipe is closed.
                let _ = term_wake_close();
                let (hw, ew) = term_wake_open();
                let _ = term_wake_close();
                let mut prev_gen: u64 = TermWakeHandle::to_u64(hw);
                let base: u64 = th_get_state();
                rt::tasks::scope(|s| {
                    let f = s.fork(move || atomic_store_at::<u32>(st, 1, Ordering::Release));
                    let _ = f.join();
                });
                let warm: u32 = atomic_swap_at::<u32>(st, 0, Ordering::AcqRel);
                let init_ok: bool = ew == 0 && base != 0 && warm == 1;
                let fds_before: u64 = th_test_count_open_fds();
                // 1. 48 barrier rounds over raw OS pthreads (adapting to however many up to 4 could be
                //    spawned, with bounded abortable waits so low `pids.max` runners never hang).
                let mut phase_a_ok: bool = init_ok;
                let rounds: u32 = 48;
                atomic_store_at::<u32>(st + TH_T_ROUNDS, rounds, Ordering::Release);
                if init_ok {
                    let entry: u64 = CFn::raw(entry());
                    let mut tids: [u64; 4] = [0u64; 4];
                    let mut spawned: u32 = 0;
                    for i in 0u64..4 {
                        let mut tid: u64 = 0;
                        if create(&mut tid, None, thread_ptr(entry), thread_ptr(st)) == 0 {
                            tids[spawned as u64 as usize] = tid;
                            spawned += 1;
                        }
                    }
                    if spawned < 2 {
                        atomic_store_at::<u32>(st + TH_T_ABORT, 1, Ordering::Release);
                        phase_a_ok = false;
                    } else {
                        atomic_store_at::<u32>(st + TH_T_READY, 1, Ordering::Release);
                        for r in 0u32..rounds {
                            if !th_test_wait_ge(st, TH_T_ARR, (r * 3 + 1) * spawned) {
                                phase_a_ok = false;
                                break;
                            }
                            atomic_store_at::<u32>(st + TH_T_WINS, 0, Ordering::Relaxed);
                            atomic_store_at::<u32>(st + TH_T_BUSYS, 0, Ordering::Relaxed);
                            atomic_store_at::<u64>(st + TH_T_WIN_GEN, 0, Ordering::Relaxed);
                            let open_step: u32 = r * 2 + 1;
                            atomic_store_at::<u32>(st + TH_T_GO, open_step, Ordering::Release);
                            if !th_test_wait_ge(st, TH_T_ARR, (r * 3 + 2) * spawned) {
                                phase_a_ok = false;
                                break;
                            }
                            let wc: u32 = atomic_load_at::<u32>(st + TH_T_WINS, Ordering::Acquire);
                            let bc: u32 = atomic_load_at::<u32>(st + TH_T_BUSYS, Ordering::Acquire);
                            let g: u64 =
                                atomic_load_at::<u64>(st + TH_T_WIN_GEN, Ordering::Acquire);
                            let rfd: i32 = th_get_fd_acq(base, TH_OFF_USER_WAKE_R);
                            let wfd: i32 = th_get_fd_acq(base, TH_OFF_USER_WAKE_W);
                            let pub_g: u64 = atomic_load_at::<u64>(
                                base + TH_OFF_USER_WAKE_GEN,
                                Ordering::Acquire,
                            );
                            let exp_g: u64 = th_next_gen(prev_gen);
                            if wc != 1
                                || bc != spawned - 1
                                || g != exp_g
                                || pub_g != g
                                || rfd < 0
                                || wfd < 0
                                || rfd == wfd
                            {
                                phase_a_ok = false;
                            } else {
                                let _ = th_wake(g);
                                if !th_test_read_one_wake(rfd) {
                                    phase_a_ok = false;
                                }
                            }
                            prev_gen = atomic_load_at::<u64>(
                                base + TH_OFF_USER_WAKE_NEXT_GEN,
                                Ordering::Acquire,
                            );
                            atomic_store_at::<u32>(st + TH_T_GO, open_step + 1, Ordering::Release);
                            if !th_test_wait_ge(st, TH_T_ARR, (r * 3 + 3) * spawned) {
                                phase_a_ok = false;
                                break;
                            }
                            if th_get_fd_acq(base, TH_OFF_USER_WAKE_R) != -1
                                || th_get_fd_acq(base, TH_OFF_USER_WAKE_W) != -1
                                || atomic_load_at::<u64>(
                                    base + TH_OFF_USER_WAKE_GEN,
                                    Ordering::Acquire,
                                ) != 0
                            {
                                phase_a_ok = false;
                            }
                        }
                    }
                    for i in 0u64..spawned as u64 {
                        if join(thread_ptr(tids[i as usize]), None) != 0 {
                            phase_a_ok = false;
                        }
                    }
                }
                let bad_a: u32 = atomic_load_at::<u32>(st + TH_T_BAD, Ordering::Acquire);
                // 2. Mixed concurrent open / close / th_wake storm over `PoolTasks` using strictly
                //    bounded, non-waiting jobs (safe even if `PoolTasks` falls back inline).
                atomic_store_at::<u64>(st + TH_T_LAST_GEN, prev_gen, Ordering::Release);
                if init_ok {
                    rt::tasks::scope(|s| {
                        let o0 = s.fork(move || th_test_storm_opener(st, 120));
                        let o1 = s.fork(move || th_test_storm_opener(st, 120));
                        let c0 = s.fork(move || th_test_storm_closer(st, 120));
                        let c1 = s.fork(move || th_test_storm_closer(st, 120));
                        let w0 = s.fork(move || th_test_storm_waker(st, 600));
                        let _ = o0.join();
                        let _ = o1.join();
                        let _ = c0.join();
                        let _ = c1.join();
                        let _ = w0.join();
                    });
                }
                let _ = term_wake_close();
                // 3. Cooperative recovery when a prior closer stopped in `TH_WAKE_CLOSING` (as after a
                //    `@budget(max_steps)` trap mid-drain), plus `IN_FLIGHT` ABA guard and physical close
                //    before `TH_WAKE_CLOSED` inside `term_wake_close_finish`.
                let mut phase_c_ok: bool = init_ok;
                if init_ok {
                    let (h1, e1) = term_wake_open();
                    let b1: u32 = term_wake_close_begin();
                    let st1: u32 =
                        atomic_load_at::<u32>(base + TH_OFF_USER_WAKE_STATE, Ordering::Acquire);
                    let (h2, e2) = term_wake_open();
                    let r2: i32 = th_get_fd_acq(base, TH_OFF_USER_WAKE_R);
                    let w2: i32 = th_get_fd_acq(base, TH_OFF_USER_WAKE_W);
                    let b2: u32 = term_wake_close_begin();
                    let _ = atomic_fetch_add_at::<u32>(
                        base + TH_OFF_USER_WAKE_IN_FLIGHT,
                        1,
                        Ordering::SeqCst,
                    );
                    let fin_busy: u32 = term_wake_close_finish();
                    let still_closing: u32 =
                        atomic_load_at::<u32>(base + TH_OFF_USER_WAKE_STATE, Ordering::Acquire);
                    let _ = atomic_fetch_sub_at::<u32>(
                        base + TH_OFF_USER_WAKE_IN_FLIGHT,
                        1,
                        Ordering::SeqCst,
                    );
                    let fin_ok: u32 = term_wake_close_finish();
                    let r2_closed: bool = match 'try_4: {
                        let _ = match sys::libc_fcntl(r2, TH_F_GETFD, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Errno { .. }) => true,
                    };
                    let w2_closed: bool = match 'try_5: {
                        let _ = match sys::libc_fcntl(w2, TH_F_GETFD, 0) {
                            Ok(v) => v,
                            Err(e) => break 'try_5 Err(e),
                        };
                        Ok(false)
                    } {
                        Ok(v) => v,
                        Err(Errno { .. }) => true,
                    };
                    let c2: i32 = term_wake_close();
                    phase_c_ok = e1 == 0
                        && b1 == TH_WAKE_CLOSING
                        && st1 == TH_WAKE_CLOSING
                        && e2 == 0
                        && TermWakeHandle::to_u64(h2) == th_next_gen(TermWakeHandle::to_u64(h1))
                        && b2 == TH_WAKE_CLOSING
                        && fin_busy == TH_WAKE_CLOSING
                        && still_closing == TH_WAKE_CLOSING
                        && fin_ok == TH_WAKE_FINISHED
                        && r2_closed
                        && w2_closed
                        && c2 == 0;
                }
                let fds_after: u64 = th_test_count_open_fds();
                let clean: bool = base != 0
                    && th_get_fd_acq(base, TH_OFF_USER_WAKE_R) == -1
                    && th_get_fd_acq(base, TH_OFF_USER_WAKE_W) == -1
                    && th_get_fd_acq(base, TH_OFF_USER_WAKE_CLOSE_W) == -1
                    && atomic_load_at::<u64>(base + TH_OFF_USER_WAKE_GEN, Ordering::Acquire) == 0
                    && atomic_load_at::<u32>(base + TH_OFF_USER_WAKE_IN_FLIGHT, Ordering::Acquire)
                        == 0
                    && atomic_load_at::<u32>(base + TH_OFF_USER_WAKE_STATE, Ordering::Acquire)
                        == TH_WAKE_CLOSED;
                let bad_bc: u32 = atomic_load_at::<u32>(st + TH_T_BAD_B, Ordering::Acquire);
                phase_a_ok
                    && phase_c_ok
                    && bad_a == 0
                    && bad_bc == 0
                    && clean
                    && fds_after == fds_before
            };
            assert!(ok);
            Ok(())
        })();
        rt_free_host(st);
        result
    });
}

pub struct ThStubWaitBridge;
impl ThStubWaitBridge {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        TERM_WAIT_BRIDGE.provide(layer)
    }
}
impl TermWaitBridge for ThStubWaitBridge {
    fn take_resumed(&self) -> i32 {
        0
    }
    fn resume_err_for(&self, _fd: i32) -> i32 {
        0
    }
    fn resume_err_for_wait(&self, _fd: i32, _extra_fd: i32) -> i32 {
        0
    }
    fn wait_watch_tty(&self, _fd: i32, _extra_fd: i32, _owner_in: i32, _owner_out: i32) -> i32 {
        0
    }
}

#[test]
fn term_host_blocking_wait_and_poll_hand_off_runnable_token_to_forked_pooltasks_worker() {
    rt::testing::check(|| {
        if target_os() as u8 >= 2 {
            return Ok(());
        }
        let ok: bool = {
            if !one_token("term_host_blocking_wait_and_poll_hand_off") {
                return Ok(());
            }
            let _layer_1 = ThStubWaitBridge::provide();

            // Ensure the pool page is initialized and has at least one detached carrier slot.
            let warm: u64 = rt::tasks::scope(|s| {
                let t = s.fork(move || 1u64);
                t.join_ok()
            });
            let result: Result<_, AnyError> = (|| {
                let mut p1: PipePair = PipePair {
                    read: -1,
                    write: -1,
                };
                let mut p2: PipePair = PipePair {
                    read: -1,
                    write: -1,
                };
                assert_eq!(th_make_nb_pipe(&mut p1), 0);
                let result: Result<_, AnyError> = (|| {
                    assert_eq!(th_make_nb_pipe(&mut p2), 0);
                    let result: Result<_, AnyError> = (|| {
                        let w1_fd: i32 = p1.write;
                        let w2_fd: i32 = p2.write;
                        let caller_tid: u64 = thread_id();
                        let (got_wait, tid1, got_poll, tid2): (i32, u64, i32, u64) =
                            rt::tasks::scope(|s| {
                                let f1 = s.fork(move || {
                                    let _ = sys::write_raw(w1_fd, b"x");
                                    thread_id()
                                });
                                let gw: i32 = term_wait(p1.read, 5_000_000_000);
                                let t1: u64 = f1.join_ok();
                                let f2 = s.fork(move || {
                                    let _ = sys::write_raw(w2_fd, b"y");
                                    thread_id()
                                });
                                let gp: i32 = term_poll(p2.read, POLLIN, 5_000);
                                let t2: u64 = f2.join_ok();
                                (gw, t1, gp, t2)
                            });
                        Ok(warm == 1
                            && tid1 != caller_tid
                            && tid2 != caller_tid
                            && got_wait > 0
                            && (got_wait & TH_BIT_INPUT) != 0
                            && got_poll == 1)
                    })();
                    {
                        let _ = sys::close(p2.read);
                        let _ = sys::close(p2.write);
                    }
                    result
                })();
                {
                    let _ = sys::close(p1.read);
                    let _ = sys::close(p1.write);
                }
                result
            })();
            {}
            result?
        };
        assert!(ok);
        Ok(())
    });
}

/// Raw POSIX pthread worker for the concurrent watch-size race: unlike `PoolTasks`, `ThreadSys.create`
/// reports the exact count of live OS threads created and never queues or runs a job inline.
pub fn th_test_watch_pthread_entry(st: u64) -> u64 {
    if st == 0 || target_os() as u8 >= 2 {
        return 0;
    }
    {
        if !th_test_wait_ge(st, TH_T_READY, 1) {
            return 0;
        }
        let idx: u32 = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_SLOT), 1, Ordering::AcqRel);
        if idx < 4 {
            atomic_store_at::<u64>(
                st.wrapping_add(TH_T_TIDS)
                    .wrapping_add((idx as u64).wrapping_mul(8)),
                thread_id(),
                Ordering::Release,
            );
        }
        let base: u64 = atomic_load_at::<u64>(st.wrapping_add(TH_T_BASE), Ordering::Acquire);
        let rounds: u32 = atomic_load_at::<u32>(st.wrapping_add(TH_T_ROUNDS), Ordering::Acquire);
        for r in 0u32..rounds {
            let open_step: u32 = r.wrapping_mul(2).wrapping_add(1);
            let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_ARR), 1, Ordering::AcqRel);
            if !th_test_wait_ge(st, TH_T_GO, open_step) {
                break;
            }
            let rc: i32 = th_watch_size(base);
            if rc == 0 {
                let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_WINS), 1, Ordering::AcqRel);
            } else if rc == libc::EBUSY {
                let _ =
                    atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_BUSYS), 1, Ordering::AcqRel);
            } else {
                let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_BAD), 1, Ordering::AcqRel);
            }
            let _ = atomic_fetch_add_at::<u32>(st.wrapping_add(TH_T_ARR), 1, Ordering::AcqRel);
            if !th_test_wait_ge(st, TH_T_GO, open_step.wrapping_add(1)) {
                break;
            }
        }
    }
    0
}

#[test]
fn th_watch_size_rejects_repeat_and_concurrent_calls_without_leaking_fds() {
    rt::testing::check(|| {
        if target_os() as u8 >= 2 || fibers_active() {
            return Ok(());
        }
        let base: u64 = th_test_alloc_zeroed();
        let result: Result<_, AnyError> = (|| {
            let st: u64 = th_test_alloc_zeroed();
            let result: Result<_, AnyError> = (|| {
                {
                    if false {
                        let _ = th_test_watch_pthread_entry(0);
                    }
                    let result: Result<_, AnyError> = (|| {
                        let pool_quiet: bool = rt_atomic_load_u64(root_at(ROOT_POOL_PAGE), 0) == 0;
                        let fds_before: u64 = th_test_count_open_fds();
                        let e1: i32 = th_watch_size(base);
                        let fds_open1: u64 = th_test_count_open_fds();
                        let r1: i32 = th_get_fd(base, TH_OFF_WAKE_R);
                        let w1: u32 =
                            atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire);
                        let st1: u32 =
                            atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire);
                        let e2: i32 = th_watch_size(base);
                        let fds_open2: u64 = th_test_count_open_fds();
                        let phase1: bool = e1 == 0
                            && r1 >= 0
                            && w1 != 0
                            && st1 == TH_WAKE_OPEN
                            && th_test_fd_open(r1)
                            && th_test_fd_open(th_decode_fd(w1))
                            && (!pool_quiet || fds_open1 == fds_before + 2)
                            && e2 == libc::EBUSY
                            && th_get_fd(base, TH_OFF_WAKE_R) == r1
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire) == w1
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_OPEN
                            && (!pool_quiet || fds_open2 == fds_open1);
                        th_unwatch_size(base);
                        th_unwatch_size(base);
                        let closed: bool = th_get_fd(base, TH_OFF_WAKE_R) == -1
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire) == 0
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_CLOSED
                            && th_load_u32(base, TH_OFF_WINCH_SET) == 0
                            && (!pool_quiet
                                || (!th_test_fd_open(r1) && !th_test_fd_open(th_decode_fd(w1))))
                            && (!pool_quiet || th_test_count_open_fds() == fds_before);
                        // Concurrent contention: 8 barriered rounds over raw OS pthreads race the same CLOSED
                        // state; exactly one wins each round and the rest see EBUSY.
                        let mut race_spawned: bool = true;
                        let mut race_rounds_ok: bool = true;
                        let mut race_tids_ok: bool = true;
                        let rounds: u32 = 8;
                        atomic_store_at::<u64>(st + TH_T_BASE, base, Ordering::Release);
                        atomic_store_at::<u32>(st + TH_T_ROUNDS, rounds, Ordering::Release);
                        let entry: u64 = CFn::raw(watch_entry());
                        let mut tids: [u64; 4] = [0u64; 4];
                        let mut spawned: u32 = 0;
                        for i in 0u64..4 {
                            let mut tid: u64 = 0;
                            if create(&mut tid, None, thread_ptr(entry), thread_ptr(st)) == 0 {
                                tids[spawned as u64 as usize] = tid;
                                spawned += 1;
                            }
                        }
                        if spawned < 2 {
                            atomic_store_at::<u32>(st + TH_T_ABORT, 1, Ordering::Release);
                            race_spawned = false;
                        } else {
                            atomic_store_at::<u32>(st + TH_T_READY, 1, Ordering::Release);
                            for r in 0u32..rounds {
                                if !th_test_wait_ge(st, TH_T_ARR, (r * 2 + 1) * spawned) {
                                    race_rounds_ok = false;
                                    break;
                                }
                                atomic_store_at::<u32>(st + TH_T_WINS, 0, Ordering::Relaxed);
                                atomic_store_at::<u32>(st + TH_T_BUSYS, 0, Ordering::Relaxed);
                                atomic_store_at::<u32>(st + TH_T_BAD, 0, Ordering::Relaxed);
                                let open_step: u32 = r * 2 + 1;
                                atomic_store_at::<u32>(st + TH_T_GO, open_step, Ordering::Release);
                                if !th_test_wait_ge(st, TH_T_ARR, (r * 2 + 2) * spawned) {
                                    race_rounds_ok = false;
                                    break;
                                }
                                let ok_count: u32 =
                                    atomic_load_at::<u32>(st + TH_T_WINS, Ordering::Acquire);
                                let busy_count: u32 =
                                    atomic_load_at::<u32>(st + TH_T_BUSYS, Ordering::Acquire);
                                let bad_count: u32 =
                                    atomic_load_at::<u32>(st + TH_T_BAD, Ordering::Acquire);
                                let r_race: i32 = th_get_fd(base, TH_OFF_WAKE_R);
                                let w_race: u32 =
                                    atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire);
                                let st_race: u32 = atomic_load_at::<u32>(
                                    base + TH_OFF_WAKE_STATE,
                                    Ordering::Acquire,
                                );
                                if ok_count != 1
                                    || busy_count != spawned - 1
                                    || bad_count != 0
                                    || r_race < 0
                                    || w_race == 0
                                    || !th_test_fd_open(r_race)
                                    || !th_test_fd_open(th_decode_fd(w_race))
                                    || st_race != TH_WAKE_OPEN
                                    || (pool_quiet && th_test_count_open_fds() != fds_before + 2)
                                {
                                    race_rounds_ok = false;
                                }
                                th_unwatch_size(base);
                                if th_get_fd(base, TH_OFF_WAKE_R) != -1
                                    || atomic_load_at::<u32>(
                                        base + TH_OFF_WAKE_W,
                                        Ordering::Acquire,
                                    ) != 0
                                    || atomic_load_at::<u32>(
                                        base + TH_OFF_WAKE_STATE,
                                        Ordering::Acquire,
                                    ) != TH_WAKE_CLOSED
                                    || th_load_u32(base, TH_OFF_WINCH_SET) != 0
                                    || (pool_quiet
                                        && (th_test_fd_open(r_race)
                                            || th_test_fd_open(th_decode_fd(w_race))))
                                    || (pool_quiet && th_test_count_open_fds() != fds_before)
                                {
                                    race_rounds_ok = false;
                                }
                                atomic_store_at::<u32>(
                                    st + TH_T_GO,
                                    open_step + 1,
                                    Ordering::Release,
                                );
                            }
                        }
                        for i in 0u64..spawned as u64 {
                            if join(thread_ptr(tids[i as usize]), None) != 0 {
                                race_rounds_ok = false;
                            }
                        }
                        if race_spawned {
                            let mut distinct_tids: u32 = 0;
                            for i in 0u64..spawned as u64 {
                                let a: u64 = atomic_load_at::<u64>(
                                    st + TH_T_TIDS + i * 8,
                                    Ordering::Acquire,
                                );
                                let mut seen_before: bool = false;
                                for j in 0u64..i {
                                    if atomic_load_at::<u64>(
                                        st + TH_T_TIDS + j * 8,
                                        Ordering::Acquire,
                                    ) == a
                                    {
                                        seen_before = true;
                                    }
                                }
                                if a != 0 && !seen_before {
                                    distinct_tids += 1;
                                }
                            }
                            race_tids_ok = distinct_tids >= 2;
                        }
                        // Reopening after th_unwatch_size succeeds and closes cleanly.
                        let e3: i32 = th_watch_size(base);
                        let r3: i32 = th_get_fd(base, TH_OFF_WAKE_R);
                        let w3: u32 =
                            atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire);
                        let open3: bool = e3 == 0
                            && r3 >= 0
                            && w3 != 0
                            && th_test_fd_open(r3)
                            && th_test_fd_open(th_decode_fd(w3))
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_OPEN
                            && (!pool_quiet || th_test_count_open_fds() == fds_before + 2);
                        th_unwatch_size(base);
                        let closed3: bool = th_get_fd(base, TH_OFF_WAKE_R) == -1
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_W, Ordering::Acquire) == 0
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_CLOSED
                            && (!pool_quiet
                                || (!th_test_fd_open(r3) && !th_test_fd_open(th_decode_fd(w3))))
                            && (!pool_quiet || th_test_count_open_fds() == fds_before);
                        // Parked BUSY / CLOSING states reject open and stay untouched by unwatch.
                        atomic_store_at::<u32>(
                            base + TH_OFF_WAKE_STATE,
                            TH_WAKE_BUSY,
                            Ordering::Release,
                        );
                        let e_busy: i32 = th_watch_size(base);
                        th_unwatch_size(base);
                        let busy_ok: bool = e_busy == libc::EBUSY
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_BUSY;
                        atomic_store_at::<u32>(
                            base + TH_OFF_WAKE_STATE,
                            TH_WAKE_CLOSING,
                            Ordering::Release,
                        );
                        let e_closing: i32 = th_watch_size(base);
                        th_unwatch_size(base);
                        let closing_ok: bool = e_closing == libc::EBUSY
                            && atomic_load_at::<u32>(base + TH_OFF_WAKE_STATE, Ordering::Acquire)
                                == TH_WAKE_CLOSING;
                        atomic_store_at::<u32>(
                            base + TH_OFF_WAKE_STATE,
                            TH_WAKE_CLOSED,
                            Ordering::Release,
                        );
                        assert!(phase1);
                        assert!(closed);
                        assert!(race_spawned);
                        assert!(race_rounds_ok);
                        assert!(race_tids_ok);
                        assert!(open3);
                        assert!(closed3);
                        assert!(busy_ok);
                        assert!(closing_ok);
                        true;
                        Ok(ControlFlow::<()>::Continue(()))
                    })();
                    th_unwatch_size(base);
                    let _ = result?;
                };
                Ok(())
            })();
            rt_free_host(st);
            result
        })();
        rt_free_host(base);
        result
    });
}
