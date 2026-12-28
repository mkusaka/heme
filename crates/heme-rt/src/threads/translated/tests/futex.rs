use crate::threads::translated::os;
use crate::threads::translated::*;

pub(crate) fn futex_zero_alloc_probe(addr: &Atomic<u32>, expected: u32, timeout_ns: u64) {
    let _budget = AllocBudget::new(0);
    park_u32_timeout(addr, expected, timeout_ns, 0);
}

pub(crate) fn fallback_sleep_zero_alloc_probe(ns: u64) {
    let _budget = AllocBudget::new(0);
    fallback_sleep_ns(ns);
}

#[test]
fn rt_futex_abi_constants_match_futex_wait_private_and_darwin_os_sync_wait() {
    rt::testing::check(|| {
        assert_eq!(FUTEX_WAIT_PRIVATE, 128);
        assert_eq!(OS_SYNC_WAIT_ON_ADDRESS_NONE, 0);
        assert_eq!(OS_CLOCK_MACH_ABSOLUTE_TIME, 32);
        assert_eq!(DARWIN_WAIT_MAX_NS, 2_147_483_647_000_000_000);
        assert_eq!(WAIT_FALLBACK_INIT_NS, 100_000);
        assert_eq!(WAIT_FALLBACK_MAX_NS, 10_000_000);
        Ok(())
    });
}

#[test]
fn rt_futex_linux_futex_nr_maps_known_arches_and_refuses_unknown_or_uncached_words() {
    rt::testing::check(|| {
        assert_eq!(linux_futex_nr(CpuArch::X86_64), 202);
        assert_eq!(linux_futex_nr(CpuArch::Aarch64), 98);
        assert!(linux_futex_nr_opt(Some(CpuArch::X86_64)) == Some(202));
        assert!(linux_futex_nr_opt(Some(CpuArch::Aarch64)) == Some(98));
        assert!(matches!(linux_futex_nr_opt(None), None));
        assert!(matches!(linux_futex_nr_from_word(0), None));
        assert!(linux_futex_nr_from_word(1) == Some(202));
        assert!(linux_futex_nr_from_word(2) == Some(98));
        assert!(matches!(linux_futex_nr_from_word(3), None));
        assert!(matches!(
            linux_futex_nr_from_word(0xFFFF_FFFF_FFFF_FFFF),
            None
        ));
        Ok(())
    });
}

#[test]
fn rt_futex_classify_linux_futex_wait_separates_wake_retry_timeout_and_persistent_errors() {
    rt::testing::check(|| {
        assert!(classify_linux_futex_wait(0, 0) == WaitOutcome::Woken);
        assert!(classify_linux_futex_wait(0, 110) == WaitOutcome::Woken);
        assert!(classify_linux_futex_wait(0, 22) == WaitOutcome::Woken);
        assert!(classify_linux_futex_wait(-1, 4) == WaitOutcome::Retry);
        assert!(classify_linux_futex_wait(-1, 11) == WaitOutcome::Retry);
        assert!(classify_linux_futex_wait(-1, 110) == WaitOutcome::Timeout);
        assert!(classify_linux_futex_wait(-1, 0) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-1, 1) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-1, 14) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-1, 22) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-1, 38) == WaitOutcome::Unsupported);
        // Darwin EAGAIN (35) and ETIMEDOUT (60) must not be misread as Linux codes.
        assert!(classify_linux_futex_wait(-1, 35) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-1, 60) == WaitOutcome::Unsupported);
        // Unexpected non-zero / non--1 syscall returns are treated as unsupported.
        assert!(classify_linux_futex_wait(1, 0) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-2, 0) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-38, 0) == WaitOutcome::Unsupported);
        assert!(classify_linux_futex_wait(-110, 0) == WaitOutcome::Unsupported);
        Ok(())
    });
}

#[test]
fn rt_futex_classify_darwin_os_sync_wait_separates_wake_retry_timeout_and_errors() {
    rt::testing::check(|| {
        assert!(classify_darwin_os_sync_wait(0, 0) == WaitOutcome::Woken);
        assert!(classify_darwin_os_sync_wait(0, 60) == WaitOutcome::Woken);
        assert!(classify_darwin_os_sync_wait(1, 0) == WaitOutcome::Woken);
        assert!(classify_darwin_os_sync_wait(42, 22) == WaitOutcome::Woken);
        assert!(classify_darwin_os_sync_wait(0x7FFF_FFFF, 0) == WaitOutcome::Woken);
        assert!(classify_darwin_os_sync_wait(-1, 4) == WaitOutcome::Retry);
        assert!(classify_darwin_os_sync_wait(-1, 60) == WaitOutcome::Timeout);
        assert!(classify_darwin_os_sync_wait(-1, 0) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 1) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 12) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 14) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 22) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 35) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-1, 78) == WaitOutcome::Unsupported);
        // Linux ETIMEDOUT (110) must not be misread as Darwin ETIMEDOUT (60).
        assert!(classify_darwin_os_sync_wait(-1, 110) == WaitOutcome::Unsupported);
        // Unexpected rc < -1 is unsupported even when errno matches EINTR or ETIMEDOUT.
        assert!(classify_darwin_os_sync_wait(-2, 0) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-2, 4) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-2, 60) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(-60, 0) == WaitOutcome::Unsupported);
        assert!(classify_darwin_os_sync_wait(i32::MIN, 0) == WaitOutcome::Unsupported);
        Ok(())
    });
}

#[test]
fn rt_futex_classify_win_wait_on_address_checks_bool_return_and_error_timeout() {
    rt::testing::check(|| {
        assert!(classify_win_wait_on_address(1, 0) == WaitOutcome::Woken);
        assert!(classify_win_wait_on_address(1, 87) == WaitOutcome::Woken);
        assert!(classify_win_wait_on_address(1, 1460) == WaitOutcome::Woken);
        assert!(classify_win_wait_on_address(-1, 87) == WaitOutcome::Woken);
        assert!(classify_win_wait_on_address(0, 1460) == WaitOutcome::Timeout);
        assert!(classify_win_wait_on_address(0, 0) == WaitOutcome::Unsupported);
        assert!(classify_win_wait_on_address(0, 50) == WaitOutcome::Unsupported);
        assert!(classify_win_wait_on_address(0, 87) == WaitOutcome::Unsupported);
        assert!(classify_win_wait_on_address(0, 120) == WaitOutcome::Unsupported);
        assert!(classify_win_wait_on_address(0, 0xFFFF_FFFF) == WaitOutcome::Unsupported);
        Ok(())
    });
}

#[test]
fn rt_futex_wait_fallback_step_doubles_from_100_us_to_10_ms_and_clamps_without_overflow() {
    rt::testing::check(|| {
        let want: [u64; 9] = [
            100_000, 200_000, 400_000, 800_000, 1_600_000, 3_200_000, 6_400_000, 10_000_000,
            10_000_000,
        ];
        let mut cur: u64 = WAIT_FALLBACK_INIT_NS;
        for i in 0u64..want.len() as u64 {
            let (s, next): (u64, u64) = wait_fallback_step(1_000_000_000, cur);
            assert_eq!(s, want[i as usize]);
            cur = next;
        }
        let (s_tiny, n_tiny): (u64, u64) = wait_fallback_step(1, 0);
        assert!(s_tiny == 1 && n_tiny == 200_000);
        let (s_mid, n_mid): (u64, u64) = wait_fallback_step(50_000, WAIT_FALLBACK_INIT_NS);
        assert!(s_mid == 50_000 && n_mid == 200_000);
        let (s_max, n_max): (u64, u64) =
            wait_fallback_step(0xFFFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF);
        assert!(s_max == WAIT_FALLBACK_MAX_NS && n_max == WAIT_FALLBACK_MAX_NS);
        let (s_half, n_half): (u64, u64) = wait_fallback_step(50_000_000, 5_000_000);
        assert!(s_half == 5_000_000 && n_half == WAIT_FALLBACK_MAX_NS);
        Ok(())
    });
}

#[test]
fn rt_futex_wait_action_after_handles_clamped_chunks_deadline_expiry_and_persistent_errors() {
    rt::testing::check(|| {
        assert!(
            wait_action_after(WaitOutcome::Woken, false, 500, 100_000)
                == WaitAction::ContinueNative(100_000)
        );
        assert!(
            wait_action_after(WaitOutcome::Retry, false, 500, 100_000)
                == WaitAction::ContinueNative(100_000)
        );
        // Clamped slice (e.g. Darwin 1 s chunk of a longer wait) stays in native mode on timeout.
        assert!(
            wait_action_after(WaitOutcome::Timeout, true, 500_000_000, 100_000)
                == WaitAction::ContinueNative(100_000)
        );
        assert!(wait_action_after(WaitOutcome::Timeout, false, 0, 100_000) == WaitAction::Break);
        // Early unclamped timeout (clock skew) sleeps the bounded remainder instead of spinning.
        assert!(
            wait_action_after(WaitOutcome::Timeout, false, 250_000, 100_000)
                == (WaitAction::SleepFallback {
                    sleep_ns: 100_000,
                    next_backoff_ns: 200_000
                })
        );
        assert!(
            wait_action_after(WaitOutcome::Unsupported, false, 0, 100_000) == WaitAction::Break
        );
        assert!(
            wait_action_after(WaitOutcome::Unsupported, true, 50_000_000, 100_000)
                == (WaitAction::SleepFallback {
                    sleep_ns: 100_000,
                    next_backoff_ns: 200_000
                })
        );
        assert!(
            wait_action_after(WaitOutcome::Unsupported, false, 25_000, 100_000)
                == (WaitAction::SleepFallback {
                    sleep_ns: 25_000,
                    next_backoff_ns: 200_000
                })
        );
        Ok(())
    });
}

#[test]
fn rt_futex_simulated_persistent_unsupported_calls_native_wait_once_and_bounds_sleeps() {
    rt::testing::check(|| {
        let deadline: u64 = 100_000_000;
        let mut now: u64 = 0;
        let mut native_calls: u64 = 0;
        let mut sleep_calls: u64 = 0;
        let mut fallback: bool = false;
        let mut backoff: u64 = WAIT_FALLBACK_INIT_NS;
        loop {
            if now >= deadline {
                break;
            }
            let rem: u64 = deadline - now;
            if fallback {
                let (s, next): (u64, u64) = wait_fallback_step(rem, backoff);
                sleep_calls = sleep_calls + 1;
                now = now + s;
                backoff = next;
                continue;
            }
            native_calls = native_calls + 1;
            // Simulated ENOSYS / Darwin fp == 0 / Windows ERROR_INVALID_PARAMETER.
            match wait_action_after(WaitOutcome::Unsupported, false, rem, backoff) {
                WaitAction::Break => break,
                WaitAction::ContinueNative(nb) => {
                    backoff = nb;
                }
                WaitAction::SleepFallback {
                    sleep_ns,
                    next_backoff_ns,
                } => {
                    sleep_calls = sleep_calls + 1;
                    now = now + sleep_ns;
                    backoff = next_backoff_ns;
                    fallback = true;
                }
            }
        }
        assert_eq!(now, deadline);
        assert_eq!(native_calls, 1);
        // 100+200+400+800+1600+3200+6400 us = 12.7 ms (7 sleeps), then 9 sleeps of <= 10 ms = 16 total.
        assert_eq!(sleep_calls, 16);
        Ok(())
    });
}

#[test]
fn rt_futex_simulated_retry_and_early_word_change_stay_native_or_exit_without_extra_sleeps() {
    rt::testing::check(|| {
        let deadline: u64 = 50_000_000;
        let mut now: u64 = 0;
        let mut word: u32 = 0;
        let mut native_calls: u64 = 0;
        let mut sleep_calls: u64 = 0;
        let mut fallback: bool = false;
        let mut backoff: u64 = WAIT_FALLBACK_INIT_NS;
        loop {
            if word != 0 || now >= deadline {
                break;
            }
            let rem: u64 = deadline - now;
            if fallback {
                let (s, next): (u64, u64) = wait_fallback_step(rem, backoff);
                sleep_calls = sleep_calls + 1;
                now = now + s;
                backoff = next;
                continue;
            }
            native_calls = native_calls + 1;
            // 1: EINTR (Retry), 2: EAGAIN (Retry) and word changes right after, 3: never reached.
            let out: WaitOutcome = if native_calls == 1 {
                classify_linux_futex_wait(-1, 4)
            } else {
                word = 1;
                classify_linux_futex_wait(-1, 11)
            };
            if matches!(out, WaitOutcome::Woken) || matches!(out, WaitOutcome::Retry) {
                continue;
            }
            match wait_action_after(out, false, rem, backoff) {
                WaitAction::Break => break,
                WaitAction::ContinueNative(nb) => {
                    backoff = nb;
                }
                WaitAction::SleepFallback {
                    sleep_ns,
                    next_backoff_ns,
                } => {
                    sleep_calls = sleep_calls + 1;
                    now = now + sleep_ns;
                    backoff = next_backoff_ns;
                    fallback = true;
                }
            }
        }
        assert_eq!(native_calls, 2);
        assert_eq!(sleep_calls, 0);
        assert!(!fallback);
        Ok(())
    });
}

/// Replays the `park_u32_timeout_raw` loop on a word that never changes, with every native wait
/// returning `outcome` on `os` and every clock reading after the first (`first`) stuck at `now`.
/// Returns `(native_calls, sleeps, slept_ns, rem)`. It gives up after `100_000` steps, so a budget
/// that never drains fails its test with `rem != 0` instead of hanging.
pub(crate) fn stalled_park_sim(
    os: u8,
    outcome: WaitOutcome,
    timeout_ns: u64,
    first: u64,
    now: u64,
) -> (u64, u64, u64, u64) {
    let mut native_calls: u64 = 0;
    let mut sleeps: u64 = 0;
    let mut slept: u64 = 0;
    let mut fallback: bool = false;
    let mut backoff: u64 = WAIT_FALLBACK_INIT_NS;
    let mut budget: WaitBudget = WaitBudget {
        rem: timeout_ns,
        last_now: first,
        stalled_retries: 0,
    };
    for _ in 0u64..100_000 {
        if budget.rem == 0 {
            break;
        }
        if fallback {
            let (s, next): (u64, u64) = wait_fallback_step(budget.rem, backoff);
            sleeps = sleeps + 1;
            slept = slept + s;
            backoff = next;
            budget = wait_budget_charge(budget, now, s);
            continue;
        }
        native_calls = native_calls + 1;
        let chunk: u64 = native_wait_chunk_ns(os, budget.rem);
        let clamped: bool = chunk < budget.rem;
        budget = wait_budget_charge(budget, now, wait_outcome_slept_ns(outcome, chunk));
        match wait_action_after(outcome, clamped, budget.rem, backoff) {
            WaitAction::Break => break,
            WaitAction::ContinueNative(nb) => {
                backoff = nb;
                let nap: u64 = wait_stalled_nap_ns(budget);
                if nap != 0 {
                    sleeps = sleeps + 1;
                    slept = slept + nap;
                    budget = wait_budget_charge(budget, now, nap);
                }
            }
            WaitAction::SleepFallback {
                sleep_ns,
                next_backoff_ns,
            } => {
                sleeps = sleeps + 1;
                slept = slept + sleep_ns;
                backoff = next_backoff_ns;
                fallback = true;
                budget = wait_budget_charge(budget, now, sleep_ns);
            }
        }
    }
    (native_calls, sleeps, slept, budget.rem)
}

#[test]
fn rt_futex_an_advancing_clock_charges_exact_elapsed_time_and_clears_stalled_retries() {
    rt::testing::check(|| {
        let b: WaitBudget = WaitBudget {
            rem: 1_000_000,
            last_now: 5_000,
            stalled_retries: 63,
        };
        // A prompt wake on a live clock keeps the rest of the budget and owes no nap.
        let woken: WaitBudget = wait_budget_charge(
            b,
            5_300,
            wait_outcome_slept_ns(WaitOutcome::Woken, 1_000_000),
        );
        assert_eq!(woken.rem, 999_700);
        assert_eq!(woken.last_now, 5_300);
        assert_eq!(woken.stalled_retries, 0);
        assert_eq!(wait_stalled_nap_ns(woken), 0);
        // An interrupted sleep charges the time that passed, not the time requested.
        let short: WaitBudget = wait_budget_charge(b, 15_000, 100_000);
        assert_eq!(short.rem, 990_000);
        assert_eq!(short.stalled_retries, 0);
        let late: WaitBudget = wait_budget_charge(b, 9_000_000, 0);
        assert_eq!(late.rem, 0);
        assert_eq!(late.last_now, 9_000_000);
        let mut cur: WaitBudget = WaitBudget {
            rem: 1_000_000,
            last_now: 0,
            stalled_retries: 0,
        };
        let mut naps: u64 = 0;
        for i in 1u64..=1_000 {
            cur = wait_budget_charge(cur, i, 0);
            if wait_stalled_nap_ns(cur) != 0 {
                naps = naps + 1;
            }
        }
        assert_eq!(cur.rem, 999_000);
        assert_eq!(naps, 0);
        Ok(())
    });
}

#[test]
fn rt_futex_a_stopped_or_backward_clock_charges_the_requested_sleep_once() {
    rt::testing::check(|| {
        for &now in [400u64, 5_000u64].iter() {
            let b: WaitBudget = WaitBudget {
                rem: 250_000,
                last_now: 5_000,
                stalled_retries: 7,
            };
            let one: WaitBudget = wait_budget_charge(b, now, 100_000);
            assert_eq!(one.rem, 150_000);
            assert_eq!(one.last_now, 105_000);
            assert_eq!(one.stalled_retries, 0);
            // The clock catches up to 205_000: only the 100_000 ns not yet charged come off.
            let caught_up: WaitBudget = wait_budget_charge(one, 205_000, 0);
            assert_eq!(caught_up.rem, 50_000);
            assert_eq!(caught_up.last_now, 205_000);
            let capped: WaitBudget = wait_budget_charge(one, now, 10_000_000);
            assert_eq!(capped.rem, 0);
            assert_eq!(capped.last_now, 255_000);
        }
        Ok(())
    });
}

#[test]
fn rt_futex_prompt_returns_on_a_stopped_clock_nap_only_at_the_stalled_retry_limit() {
    rt::testing::check(|| {
        for &outcome in [WaitOutcome::Woken, WaitOutcome::Retry].iter() {
            let mut b: WaitBudget = WaitBudget {
                rem: 1_000_000,
                last_now: 0,
                stalled_retries: 0,
            };
            let mut early_naps: u64 = 0;
            for _ in 1u32..WAIT_STALLED_RETRY_LIMIT {
                b = wait_budget_charge(b, 0, wait_outcome_slept_ns(outcome, 1_000_000));
                if wait_stalled_nap_ns(b) != 0 {
                    early_naps = early_naps + 1;
                }
            }
            assert_eq!(early_naps, 0);
            assert_eq!(b.rem, 1_000_000);
            assert_eq!(b.stalled_retries, WAIT_STALLED_RETRY_LIMIT - 1);
            b = wait_budget_charge(b, 0, wait_outcome_slept_ns(outcome, 1_000_000));
            assert_eq!(b.rem, 1_000_000);
            assert_eq!(b.stalled_retries, WAIT_STALLED_RETRY_LIMIT);
            assert_eq!(wait_stalled_nap_ns(b), WAIT_FALLBACK_INIT_NS);
            b = wait_budget_charge(b, 0, WAIT_FALLBACK_INIT_NS);
            assert_eq!(b.rem, 900_000);
            assert_eq!(b.stalled_retries, 0);
            assert_eq!(wait_stalled_nap_ns(b), 0);
        }
        assert_eq!(
            wait_stalled_nap_ns(WaitBudget {
                rem: 1_000,
                last_now: 0,
                stalled_retries: WAIT_STALLED_RETRY_LIMIT
            }),
            1_000
        );
        assert_eq!(
            wait_stalled_nap_ns(WaitBudget {
                rem: 0,
                last_now: 0,
                stalled_retries: WAIT_STALLED_RETRY_LIMIT
            }),
            0
        );
        Ok(())
    });
}

#[test]
fn rt_futex_budget_accounting_saturates_at_u64_bounds() {
    rt::testing::check(|| {
        let full: WaitBudget = WaitBudget {
            rem: u64::MAX,
            last_now: u64::MAX,
            stalled_retries: u32::MAX,
        };
        let kept: WaitBudget = wait_budget_charge(full, 0, 0);
        assert_eq!(kept.rem, u64::MAX);
        assert_eq!(kept.stalled_retries, WAIT_STALLED_RETRY_LIMIT);
        let drained: WaitBudget = wait_budget_charge(full, 0, u64::MAX);
        assert_eq!(drained.rem, 0);
        assert_eq!(drained.last_now, u64::MAX);
        let jumped: WaitBudget = wait_budget_charge(
            WaitBudget {
                rem: 1,
                last_now: 0,
                stalled_retries: 0,
            },
            u64::MAX,
            u64::MAX,
        );
        assert_eq!(jumped.rem, 0);
        assert_eq!(jumped.last_now, u64::MAX);
        let ticked: WaitBudget = wait_budget_charge(
            WaitBudget {
                rem: u64::MAX,
                last_now: 0,
                stalled_retries: 0,
            },
            1,
            0,
        );
        assert_eq!(ticked.rem, u64::MAX - 1);
        Ok(())
    });
}

#[test]
fn rt_futex_native_wait_chunk_ns_caps_each_os_slice_without_overflow() {
    rt::testing::check(|| {
        let linux_max: u64 = 2_147_483_647_000_000_000;
        for &(os, max_ns) in [
            (0u8, linux_max),
            (1u8, DARWIN_WAIT_MAX_NS),
            (2u8, WIN_WAIT_MAX_NS),
        ]
        .iter()
        {
            assert_eq!(native_wait_chunk_ns(os, 1), 1);
            assert_eq!(native_wait_chunk_ns(os, max_ns - 1), max_ns - 1);
            assert_eq!(native_wait_chunk_ns(os, max_ns), max_ns);
            assert_eq!(native_wait_chunk_ns(os, max_ns + 1), max_ns);
            assert_eq!(native_wait_chunk_ns(os, u64::MAX), max_ns);
        }
        Ok(())
    });
}

#[test]
fn rt_futex_every_native_outcome_ends_the_wait_on_a_stopped_or_backward_clock() {
    rt::testing::check(|| {
        for &(first, now) in [
            (0u64, 0u64),
            (12_345u64, 12_345u64),
            (1_000_000u64, 400u64),
            (u64::MAX, u64::MAX),
        ]
        .iter()
        {
            // An unclamped timeout is the whole wait.
            assert!(
                stalled_park_sim(0, WaitOutcome::Timeout, 5_000_000, first, now) == (1, 0, 0, 0)
            );
            // Darwin waits up to DARWIN_WAIT_MAX_NS per slice; clamped timeouts charge one slice each.
            assert!(
                stalled_park_sim(1, WaitOutcome::Timeout, 3_500_000_000, first, now)
                    == (1, 0, 0, 0)
            );
            assert!(
                stalled_park_sim(1, WaitOutcome::Timeout, DARWIN_WAIT_MAX_NS + 1, first, now)
                    == (2, 0, 0, 0)
            );
            assert!(
                stalled_park_sim(1, WaitOutcome::Timeout, u64::MAX, first, now) == (9, 0, 0, 0)
            );
            assert!(
                stalled_park_sim(2, WaitOutcome::Timeout, WIN_WAIT_MAX_NS + 1, first, now)
                    == (2, 0, 0, 0)
            );
            assert!(
                stalled_park_sim(0, WaitOutcome::Timeout, u64::MAX, first, now) == (9, 0, 0, 0)
            );
            // One native call, then the same 16 backoff sleeps an advancing clock takes for 100 ms.
            assert!(
                stalled_park_sim(0, WaitOutcome::Unsupported, 100_000_000, first, now)
                    == (1, 16, 100_000_000, 0)
            );
            // Prompt returns nap 100 + 100 + 50 us, each after 64 native calls.
            assert!(
                stalled_park_sim(0, WaitOutcome::Retry, 250_000, first, now)
                    == (192, 3, 250_000, 0)
            );
            assert!(
                stalled_park_sim(1, WaitOutcome::Woken, 250_000, first, now)
                    == (192, 3, 250_000, 0)
            );
            assert!(
                stalled_park_sim(0, WaitOutcome::Retry, 1_000, first, now) == (64, 1, 1_000, 0)
            );
        }
        Ok(())
    });
}

#[test]
fn rt_futex_live_zero_timeout_mismatch_short_timeout_and_fallback_sleep_are_zero_alloc() {
    rt::testing::check(|| {
        let word = rt::Atomic::<u32>::new(0);
        let addr = &word;
        futex_zero_alloc_probe(addr, 0, 0);
        futex_zero_alloc_probe(addr, 1, 0xFFFF_FFFF_FFFF_FFFF);
        let t0: u64 = rt::monotonic_ns();
        futex_zero_alloc_probe(addr, 0, 5_000_000);
        let elapsed: u64 = rt::monotonic_ns() - t0;
        assert!(elapsed >= 4_000_000 && elapsed < 500_000_000);
        let s0: u64 = rt::monotonic_ns();
        fallback_sleep_zero_alloc_probe(2_000_000);
        let selapsed: u64 = rt::monotonic_ns() - s0;
        assert!(selapsed >= 1_000_000 && selapsed < 500_000_000);
        fallback_sleep_zero_alloc_probe(0);
        let _ = rt::Atomic::<u32>::into_inner(word);
        Ok(())
    });
}

#[test]
fn rt_futex_cross_thread_wake_one_u32_wakes_park_u32_timeout_promptly() {
    rt::testing::check(|| {
        let word = rt::Atomic::<u32>::new(0);
        let addr = &word;
        let t0: u64 = rt::monotonic_ns();
        rt::tasks::scope(|scope_11__| {
            let t = scope_11__.fork(move || -> Result<_, std::convert::Infallible> {
                let g0: u64 = rt::monotonic_ns();
                while rt::monotonic_ns() - g0 < 5_000_000 {
                    fallback_sleep_ns(1_000_000);
                }
                addr.store(1, rt::sync::Ordering::Release);
                os::wake_one(addr);
                Ok(())
            });
            park_u32_timeout(addr, 0, 2_000_000_000, 0);
            let _ = t.join();
        });
        let elapsed: u64 = rt::monotonic_ns() - t0;
        assert_eq!(rt::Atomic::load(&word, rt::sync::Ordering::Acquire), 1);
        assert!(elapsed < 500_000_000);
        let _ = rt::Atomic::<u32>::into_inner(word);
        Ok(())
    });
}

#[test]
fn rt_futex_live_linux_futex_syscall_classifies_eagain_etimedout_and_invalid_op_via_errno() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let saved: u64 = os::host_cpu_word();
        let end_13__ = 'defer_13: {
            os::set_host_cpu_word(0u64);
            let resolved: Option<i64> = resolve_linux_futex_nr();
            let expected_nr: Option<i64> = linux_futex_nr_opt(rt::os::host_arch_raw());
            assert!(resolved == expected_nr);
            let nr: i64 = match resolved {
                Some(n) => n,
                None => break 'defer_13 Ok(()),
            };
            assert_eq!(os::host_cpu_word(), (if nr == 98 { 2 } else { 1 }));
            // A bogus non-0/1/2 cached word is rejected and re-probed rather than treated as x86_64.
            os::set_host_cpu_word(99u64);
            assert!(resolve_linux_futex_nr() == Some(nr));
            let word = rt::Atomic::<u32>::new(7);
            let addr = &word;
            let mut ts_short: Timespec = Timespec {
                sec: 0,
                nsec: 1_000_000,
            };
            // Mismatched expected value -> -1 with EAGAIN (11) -> Retry.
            let rc_eagain: i64 =
                wait_sys::futex_wait(nr, addr, FUTEX_WAIT_PRIVATE, 8, &mut ts_short, 0, 0);
            let err_eagain: i32 = if rc_eagain == -1 { os::errno(0i32) } else { 0 };
            assert!(classify_linux_futex_wait(rc_eagain, err_eagain) == WaitOutcome::Retry);
            // Matching value with 1 ms timeout -> -1 with ETIMEDOUT (110) -> Timeout.
            let rc_to: i64 =
                wait_sys::futex_wait(nr, addr, FUTEX_WAIT_PRIVATE, 7, &mut ts_short, 0, 0);
            let err_to: i32 = if rc_to == -1 { os::errno(0i32) } else { 0 };
            assert!(classify_linux_futex_wait(rc_to, err_to) == WaitOutcome::Timeout);
            // Invalid futex op (-1) -> -1 with ENOSYS/EINVAL -> Unsupported.
            let rc_bad: i64 = wait_sys::futex_wait(nr, addr, -1, 7, &mut ts_short, 0, 0);
            let err_bad: i32 = if rc_bad == -1 { os::errno(0i32) } else { 0 };
            assert!(classify_linux_futex_wait(rc_bad, err_bad) == WaitOutcome::Unsupported);
            let _ = rt::Atomic::<u32>::into_inner(word);
            Ok(())
        };
        os::set_host_cpu_word(saved);
        end_13__
    });
}

#[test]
fn rt_futex_live_darwin_os_sync_wait_on_address_with_timeout_outcomes_and_wake() {
    rt::testing::check(|| {
        if !cfg!(target_os = "macos") {
            return Ok(());
        }
        let word = rt::Atomic::<u32>::new(7);
        let addr = &word;
        // Mismatched expected value returns >= 0 immediately -> Woken.
        let rc_miss = wait_sys::os_sync_wait_timeout(
            addr,
            8,
            4,
            OS_SYNC_WAIT_ON_ADDRESS_NONE,
            OS_CLOCK_MACH_ABSOLUTE_TIME,
            1_000_000,
        );
        let err_miss = if rc_miss == -1 { os::errno(0) } else { 0 };
        assert!(classify_darwin_os_sync_wait(rc_miss, err_miss) == WaitOutcome::Woken);
        // Matching value with 1 ms timeout -> -1 with ETIMEDOUT (60) -> Timeout.
        // Retry boundedly on transient EINTR (4) or a spurious wakeup.
        let mut rc_to: i32 = 0;
        let mut err_to: i32 = 0;
        for _ in 0u64..16 {
            rc_to = wait_sys::os_sync_wait_timeout(
                addr,
                7,
                4,
                OS_SYNC_WAIT_ON_ADDRESS_NONE,
                OS_CLOCK_MACH_ABSOLUTE_TIME,
                1_000_000,
            );
            err_to = if rc_to == -1 { os::errno(0) } else { 0 };
            if !(rc_to >= 0 || (rc_to == -1 && err_to == DARWIN_EINTR)) {
                break;
            }
        }
        assert_eq!(rc_to, -1);
        assert_eq!(err_to, 60);
        assert!(classify_darwin_os_sync_wait(rc_to, err_to) == WaitOutcome::Timeout);
        // Zero timeout_ns is rejected with EINVAL (22) -> Unsupported.
        let rc_zero = wait_sys::os_sync_wait_timeout(
            addr,
            7,
            4,
            OS_SYNC_WAIT_ON_ADDRESS_NONE,
            OS_CLOCK_MACH_ABSOLUTE_TIME,
            0,
        );
        let err_zero = if rc_zero == -1 { os::errno(0) } else { 0 };
        assert_eq!(rc_zero, -1);
        assert_eq!(err_zero, 22);
        assert!(classify_darwin_os_sync_wait(rc_zero, err_zero) == WaitOutcome::Unsupported);
        // Zero-alloc timed wait wakes promptly on wake_all_u32 from another thread.
        // Guard against OffPoolTasks running inline on a thread-exhausted host.
        let entering = rt::Atomic::<u32>::new(0);
        let entering_a = &entering;
        let owner = os::thread_id();
        let t0 = rt::monotonic_ns();
        rt::tasks::scope(|scope_15__| {
            let t = scope_15__.fork(move || -> Result<_, std::convert::Infallible> {
                if os::thread_id() != owner {
                    for _ in 0u64..1000 {
                        if entering_a.load(rt::sync::Ordering::Acquire) != 0 {
                            break;
                        }
                        fallback_sleep_ns(100_000);
                    }
                    fallback_sleep_ns(10_000_000);
                }
                addr.store(9, rt::sync::Ordering::Release);
                os::wake_all(addr);
                Ok(())
            });
            entering_a.store(1, rt::sync::Ordering::Release);
            futex_zero_alloc_probe(addr, 7, 5_000_000_000);
            let _ = t.join();
        });
        let elapsed = rt::monotonic_ns() - t0;
        assert_eq!(rt::Atomic::load(&word, rt::sync::Ordering::Acquire), 9);
        assert!(elapsed < 2_000_000_000);
        let _ = rt::Atomic::<u32>::into_inner(entering);
        let _ = rt::Atomic::<u32>::into_inner(word);
        Ok(())
    });
}

pub(crate) fn park_point_next_step_zero_alloc_probe(
    budget: WaitBudget,
    now: u64,
    last_step: u64,
    slice_ns: u64,
) -> (WaitBudget, u64) {
    let _budget = AllocBudget::new(0);
    park_point_next_step(budget, now, last_step, slice_ns)
}

pub(crate) fn wait_budget_start_zero_alloc_probe(
    timeout_ns: u64,
    now: u64,
    min_last_now: u64,
) -> WaitBudget {
    let _budget = AllocBudget::new(0);
    wait_budget_start(timeout_ns, now, min_last_now)
}

#[test]
fn rt_sync_park_point_next_step_drains_budget_when_clock_ticks_past_start_and_stalls() {
    rt::testing::check(|| {
        // Ticks +1 ns past start, then stalls: all remaining time is charged once.
        let a_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (a_b1, a_s1) = park_point_next_step_zero_alloc_probe(a_budget, 1001, 0, 30);
        assert!(a_s1 == 30 && a_b1.rem == 99);
        let (a_b2, a_s2) = park_point_next_step_zero_alloc_probe(a_b1, 1001, a_s1, 30);
        assert!(a_s2 == 30 && a_b2.rem == 69);
        let (a_b3, a_s3) = park_point_next_step_zero_alloc_probe(a_b2, 1001, a_s2, 30);
        assert!(a_s3 == 30 && a_b3.rem == 39);
        let (a_b4, a_s4) = park_point_next_step_zero_alloc_probe(a_b3, 1001, a_s3, 30);
        assert!(a_s4 == 9 && a_b4.rem == 9);
        let (a_b5, a_s5) = park_point_next_step_zero_alloc_probe(a_b4, 1001, a_s4, 30);
        assert!(a_s5 == 0 && a_b5.rem == 0);
        let a_steps: Vec<u64> = vec![a_s1, a_s2, a_s3, a_s4, a_s5];
        assert!(a_steps == vec![30, 30, 30, 9, 0]);
        // Same tick-then-stall with slice = 0: the single unclamped slice drains the budget.
        let b_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (b_b1, b_s1) = park_point_next_step_zero_alloc_probe(b_budget, 1001, 0, 0);
        assert!(b_b1.rem == 99 && b_s1 == 99);
        let (b_b2, b_s2) = park_point_next_step_zero_alloc_probe(b_b1, 1001, b_s1, 0);
        assert!(b_b2.rem == 0 && b_s2 == 0);
        let b_steps: Vec<u64> = vec![b_s1, b_s2];
        assert!(b_steps == vec![99, 0]);
        // Stall at start, then tick +1 ns and stall again: rem never jumps back up.
        let c_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (c_b1, c_s1) = park_point_next_step_zero_alloc_probe(c_budget, 1000, 0, 30);
        assert!(c_b1.rem == 100 && c_s1 == 30);
        let (c_b2, c_s2) = park_point_next_step_zero_alloc_probe(c_b1, 1000, c_s1, 30);
        assert!(c_b2.rem == 70 && c_s2 == 30);
        let (c_b3, c_s3) = park_point_next_step_zero_alloc_probe(c_b2, 1001, c_s2, 30);
        assert!(c_b3.rem == 40 && c_s3 == 30);
        let (c_b4, c_s4) = park_point_next_step_zero_alloc_probe(c_b3, 1001, c_s3, 30);
        assert!(c_b4.rem == 10 && c_s4 == 10);
        let (c_b5, c_s5) = park_point_next_step_zero_alloc_probe(c_b4, 1001, c_s4, 30);
        assert!(c_b5.rem == 0 && c_s5 == 0);
        assert!(
            c_b1.rem <= c_budget.rem
                && c_b2.rem <= c_b1.rem
                && c_b3.rem <= c_b2.rem
                && c_b4.rem <= c_b3.rem
                && c_b5.rem <= c_b4.rem
        );
        let c_steps: Vec<u64> = vec![c_s1, c_s2, c_s3, c_s4, c_s5];
        assert!(c_steps == vec![30, 30, 30, 10, 0]);
        // Backward step then catch-up: each slice is charged once and last_now stays monotonic.
        let d_budget: WaitBudget = WaitBudget {
            rem: 150,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (d_b1, d_s1) = park_point_next_step_zero_alloc_probe(d_budget, 1010, 0, 30);
        assert!(d_b1.rem == 140 && d_b1.last_now == 1010 && d_s1 == 30);
        let (d_b2, d_s2) = park_point_next_step_zero_alloc_probe(d_b1, 1005, d_s1, 30);
        assert!(d_b2.rem == 110 && d_b2.last_now == 1040 && d_s2 == 30);
        let (d_b3, d_s3) = park_point_next_step_zero_alloc_probe(d_b2, 0, d_s2, 30);
        assert!(d_b3.rem == 80 && d_b3.last_now == 1070 && d_s3 == 30);
        let (d_b4, d_s4) = park_point_next_step_zero_alloc_probe(d_b3, 1085, d_s3, 30);
        assert!(d_b4.rem == 65 && d_b4.last_now == 1085 && d_s4 == 30);
        let (d_b5, d_s5) = park_point_next_step_zero_alloc_probe(d_b4, 1150, d_s4, 30);
        assert!(d_b5.rem == 0 && d_s5 == 0);
        // Advancing clock with an early return charges only the 5 ns elapsed since last_now.
        let e_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (e_b1, e_s1) = park_point_next_step_zero_alloc_probe(e_budget, 1005, 0, 30);
        assert!(e_b1.rem == 95 && e_s1 == 30);
        let (e_b2, e_s2) = park_point_next_step_zero_alloc_probe(e_b1, 1010, e_s1, 30);
        assert!(e_b2.rem == 90 && e_s2 == 30);
        // Dead clock (start = 0): each completed slice is charged as requested.
        let f_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 0,
            stalled_retries: 0,
        };
        let (f_b1, f_s1) = park_point_next_step_zero_alloc_probe(f_budget, 0, 0, 30);
        assert!(f_b1.rem == 100 && f_s1 == 30);
        let (f_b2, f_s2) = park_point_next_step_zero_alloc_probe(f_b1, 0, f_s1, 30);
        assert!(f_b2.rem == 70 && f_s2 == 30);
        let (f_b3, f_s3) = park_point_next_step_zero_alloc_probe(f_b2, 0, f_s2, 30);
        assert!(f_b3.rem == 40 && f_s3 == 30);
        let (f_b4, f_s4) = park_point_next_step_zero_alloc_probe(f_b3, 0, f_s3, 30);
        assert!(f_b4.rem == 10 && f_s4 == 10);
        let (f_b5, f_s5) = park_point_next_step_zero_alloc_probe(f_b4, 0, f_s4, 30);
        assert!(f_b5.rem == 0 && f_s5 == 0);
        let f_steps: Vec<u64> = vec![f_s1, f_s2, f_s3, f_s4, f_s5];
        assert!(f_steps == vec![30, 30, 30, 10, 0]);
        // Handoff already exhausted the budget: the first call parks nothing.
        let g_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (g_b1, g_s1) = park_point_next_step_zero_alloc_probe(g_budget, 1150, 0, 30);
        assert!(g_s1 == 0 && g_b1.rem == 0);
        // Near std.u64.MAX: saturation keeps last_now at MAX and terminates without overflow.
        let h_start: u64 = u64::MAX - 5;
        let h_now: u64 = u64::MAX - 2;
        let h_budget: WaitBudget = WaitBudget {
            rem: 100,
            last_now: h_start,
            stalled_retries: 0,
        };
        let (h_b1, h_s1) = park_point_next_step_zero_alloc_probe(h_budget, h_now, 0, 30);
        assert!(h_b1.rem == 97 && h_s1 == 30);
        let (h_b2, h_s2) = park_point_next_step_zero_alloc_probe(h_b1, h_now, h_s1, 30);
        assert!(h_b2.rem == 67 && h_b2.last_now == u64::MAX && h_s2 == 30);
        let (h_b3, h_s3) = park_point_next_step_zero_alloc_probe(h_b2, h_now, h_s2, 30);
        assert!(h_b3.rem == 37 && h_b3.last_now == u64::MAX && h_s3 == 30);
        let (h_b4, h_s4) = park_point_next_step_zero_alloc_probe(h_b3, h_now, h_s3, 30);
        assert!(h_b4.rem == 7 && h_b4.last_now == u64::MAX && h_s4 == 7);
        let (h_b5, h_s5) = park_point_next_step_zero_alloc_probe(h_b4, h_now, h_s4, 30);
        assert!(h_b5.rem == 0 && h_b5.last_now == u64::MAX && h_s5 == 0);
        let h_steps: Vec<u64> = vec![h_s1, h_s2, h_s3, h_s4, h_s5];
        assert!(h_steps == vec![30, 30, 30, 7, 0]);
        // Full rem at std.u64.MAX with slice 0: one step covers it and the next stalls to 0.
        let h_max_budget: WaitBudget = WaitBudget {
            rem: u64::MAX,
            last_now: h_start,
            stalled_retries: 0,
        };
        let (h_max1, h_max_s1) = park_point_next_step_zero_alloc_probe(h_max_budget, h_start, 0, 0);
        assert!(h_max1.rem == u64::MAX && h_max1.last_now == h_start && h_max_s1 == u64::MAX);
        let (h_max2, h_max_s2) =
            park_point_next_step_zero_alloc_probe(h_max1, h_start, h_max_s1, 0);
        assert!(h_max2.rem == 0 && h_max2.last_now == u64::MAX && h_max_s2 == 0);
        Ok(())
    });
}

#[test]
fn rt_sync_park_point_min_last_now_prevents_inner_waitbudget_double_charge_on_catch_up() {
    rt::testing::check(|| {
        // Stall then catch-up: the first stalled step leaves `last_now` at `start`; the second
        // stalled step (`b2`) charges the 30 ms slice once via `last_step`, and catch-up happens inside
        // the inner slice, whose budget is seeded at `start` and floored at the outer `last_now`.
        let start: u64 = 1000;
        let ns: u64 = 60_000_000;
        let s: u64 = 30_000_000;
        let b0: WaitBudget = WaitBudget {
            rem: ns,
            last_now: start,
            stalled_retries: 0,
        };
        let (b1, s1) = park_point_next_step(b0, start, 0, s);
        assert!(b1.rem == ns && b1.last_now == start && s1 == s);
        let (b2, s2) = park_point_next_step(b1, start, s1, s);
        assert!(b2.rem == 30_000_000 && b2.last_now == 30_001_000 && s2 == 30_000_000);
        let inner0: WaitBudget = wait_budget_start_zero_alloc_probe(30_000_000, start, b2.last_now);
        assert!(inner0.rem == 30_000_000 && inner0.last_now == 30_001_000);
        let inner_partial: WaitBudget = wait_budget_charge(
            inner0,
            15_001_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 1_000_000),
        );
        assert!(inner_partial.rem == 30_000_000 && inner_partial.last_now == 30_001_000);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Woken,
                false,
                inner_partial.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::ContinueNative(..)
        ));
        let inner_full: WaitBudget = wait_budget_charge(
            inner0,
            30_001_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 1_000_000),
        );
        assert!(inner_full.rem == 30_000_000 && inner_full.last_now == 30_001_000);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Woken,
                false,
                inner_full.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::ContinueNative(..)
        ));
        let inner_retry: WaitBudget = wait_budget_charge(
            inner0,
            30_001_000,
            wait_outcome_slept_ns(WaitOutcome::Retry, 1_000_000),
        );
        assert!(inner_retry.rem == 30_000_000 && inner_retry.last_now == 30_001_000);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Retry,
                false,
                inner_retry.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::ContinueNative(..)
        ));
        let inner_timeout: WaitBudget = wait_budget_charge(
            inner0,
            30_001_000,
            wait_outcome_slept_ns(WaitOutcome::Timeout, 30_000_000),
        );
        assert_eq!(inner_timeout.rem, 0);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Timeout,
                false,
                inner_timeout.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::Break
        ));
        let (b3, s3) = park_point_next_step(b2, 30_001_000, s2, s);
        assert!(b3.rem == 0 && s3 == 0 && s1 + s2 == ns);
        // Backward step then recovery up to (not past) `last_now`: no charge leaks into the inner slice.
        let d0: WaitBudget = WaitBudget {
            rem: 150_000_000,
            last_now: 1000,
            stalled_retries: 0,
        };
        let (d1, ds1) = park_point_next_step(d0, 1010, 0, 30_000_000);
        assert!(d1.rem == 149_999_990 && d1.last_now == 1010 && ds1 == 30_000_000);
        let (d2, ds2) = park_point_next_step(d1, 1005, ds1, 30_000_000);
        assert!(d2.rem == 119_999_990 && d2.last_now == 30_001_010 && ds2 == 30_000_000);
        let back_inner0: WaitBudget =
            wait_budget_start_zero_alloc_probe(30_000_000, 1005, d2.last_now);
        assert!(back_inner0.rem == 30_000_000 && back_inner0.last_now == 30_001_010);
        let back_inner: WaitBudget = wait_budget_charge(
            back_inner0,
            30_001_010,
            wait_outcome_slept_ns(WaitOutcome::Woken, 30_000_000),
        );
        assert_eq!(back_inner.rem, 30_000_000);
        // Transient `0` at inner entry: the outer `last_now` floor keeps the inner budget intact.
        let zero_inner0: WaitBudget = wait_budget_start_zero_alloc_probe(500, 0, 1000);
        assert!(zero_inner0.rem == 500 && zero_inner0.last_now == 1000);
        let zero_inner: WaitBudget = wait_budget_charge(
            zero_inner0,
            1000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 500),
        );
        assert_eq!(zero_inner.rem, 500);
        // Stall then overshoot past the floor: the inner budget charges only the post-floor overshoot.
        let over_inner0: WaitBudget =
            wait_budget_start_zero_alloc_probe(30_000_000, 1000, 30_001_000);
        assert!(over_inner0.rem == 30_000_000 && over_inner0.last_now == 30_001_000);
        let over_inner: WaitBudget = wait_budget_charge(
            over_inner0,
            45_001_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 30_000_000),
        );
        assert!(over_inner.rem == 15_000_000 && over_inner.last_now == 45_001_000);
        // Zero-floor control (`min_last_now = 0`, e.g. `park_u32_timeout_raw`): keeps the live `now` reading.
        let live_inner: WaitBudget =
            wait_budget_start_zero_alloc_probe(30_000_000, 1_000_000_000, 0);
        assert!(live_inner.rem == 30_000_000 && live_inner.last_now == 1_000_000_000);
        // Failed baseline (`now == 0, min_last_now == 0`): pins `last_now` to `std.u64.MAX` so a later
        // `0 -> T` recovery cannot drain the budget on a prompt wake, while a timeout still drains it.
        let no_base = wait_budget_start_zero_alloc_probe(30_000_000, 0, 0);
        assert!(no_base.rem == 30_000_000 && no_base.last_now == u64::MAX);
        assert_eq!(no_base.stalled_retries, 0);
        let no_base_woken = wait_budget_charge(
            no_base,
            1_000_000_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 1_000_000),
        );
        assert!(no_base_woken.rem == 30_000_000 && no_base_woken.last_now == u64::MAX);
        let no_base_done = wait_budget_charge(
            no_base_woken,
            1_000_000_000,
            wait_outcome_slept_ns(WaitOutcome::Timeout, 30_000_000),
        );
        assert!(no_base_done.rem == 0 && no_base_done.last_now == u64::MAX);
        // Transient `0` at outer entry (`start == 0`, `min_last_now == 0`): [[wait_budget_start]] pins
        // `last_now` to `std.u64.MAX`, so `park_point` stays in sleep-only accounting and a live
        // recovery reading cannot exhaust the inner slice.
        assert_eq!(
            wait_budget_start(ns, 1_000, 30_001_000).last_now,
            30_001_000
        );
        assert_eq!(wait_budget_start(ns, 0, 0).last_now, u64::MAX);
        assert_eq!(
            wait_budget_start(ns, 80_000_000, u64::MAX).last_now,
            u64::MAX
        );
        let z0 = wait_budget_start(ns, 0, 0);
        let (z1, zs1) = park_point_next_step(z0, 0, 0, s);
        assert_eq!(z1.rem, ns);
        assert_eq!(z1.last_now, u64::MAX);
        assert_eq!(zs1, s);
        let z_floor0 = z1.last_now;
        let z_inner0: WaitBudget =
            wait_budget_start_zero_alloc_probe(30_000_000, 1_000_000_000, z_floor0);
        assert!(z_inner0.rem == 30_000_000 && z_inner0.last_now == u64::MAX);
        let z_woken0: WaitBudget = wait_budget_charge(
            z_inner0,
            1_030_000_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, 1_000_000),
        );
        assert!(z_woken0.rem == 30_000_000 && z_woken0.last_now == u64::MAX);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Woken,
                false,
                z_woken0.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::ContinueNative(..)
        ));
        let z_timeout0: WaitBudget = wait_budget_charge(
            z_inner0,
            1_030_000_000,
            wait_outcome_slept_ns(WaitOutcome::Timeout, 30_000_000),
        );
        assert!(z_timeout0.rem == 0 && z_timeout0.last_now == u64::MAX);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Timeout,
                false,
                z_timeout0.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::Break
        ));
        let (z2, zs2) = park_point_next_step(z1, 0, zs1, s);
        assert_eq!(z2.rem, 30_000_000);
        assert_eq!(z2.last_now, u64::MAX);
        assert_eq!(zs2, s);
        let z_floor1 = z2.last_now;
        let z_inner1: WaitBudget = wait_budget_start_zero_alloc_probe(30_000_000, 0, z_floor1);
        assert!(z_inner1.rem == 30_000_000 && z_inner1.last_now == u64::MAX);
        let z_retry1: WaitBudget = wait_budget_charge(
            z_inner1,
            1_030_000_000,
            wait_outcome_slept_ns(WaitOutcome::Retry, 1_000_000),
        );
        assert!(z_retry1.rem == 30_000_000 && z_retry1.last_now == u64::MAX);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Retry,
                false,
                z_retry1.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::ContinueNative(..)
        ));
        let z_timeout1: WaitBudget = wait_budget_charge(
            z_inner1,
            1_030_000_000,
            wait_outcome_slept_ns(WaitOutcome::Timeout, 30_000_000),
        );
        assert!(z_timeout1.rem == 0 && z_timeout1.last_now == u64::MAX);
        assert!(matches!(
            wait_action_after(
                WaitOutcome::Timeout,
                false,
                z_timeout1.rem,
                WAIT_FALLBACK_INIT_NS
            ),
            WaitAction::Break
        ));
        assert_eq!(zs1 + zs2, 60_000_000);
        // Outer watermark 100 ms with 10 ms remaining, backward step to 80 ms on `park_point` entry,
        // then 100 ms after handoff: `min_last_now` prevents `park_point` (and its inner
        // `park_u32_timeout`) from expiring an unserved wait before entering the futex.
        let bw0 = wait_budget_start(10_000_000, 80_000_000, 100_000_000);
        assert_eq!(bw0.rem, 10_000_000);
        assert_eq!(bw0.last_now, 100_000_000);
        let (bw1, bw_step1) = park_point_next_step(bw0, 100_000_000, 0, 0);
        assert_eq!(bw1.rem, 10_000_000);
        assert_eq!(bw1.last_now, 100_000_000);
        assert_eq!(bw_step1, 10_000_000);
        let bw_inner = wait_budget_start_zero_alloc_probe(bw_step1, 80_000_000, bw1.last_now);
        assert_eq!(bw_inner.last_now, 100_000_000);
        let bw_woken = wait_budget_charge(
            bw_inner,
            100_000_000,
            wait_outcome_slept_ns(WaitOutcome::Woken, bw_step1),
        );
        assert_eq!(bw_woken.rem, 10_000_000);
        assert_eq!(bw_woken.last_now, 100_000_000);
        let (bw2, bw_step2) = park_point_next_step(bw1, 100_000_000, bw_step1, 0);
        assert_eq!(bw2.rem, 0);
        assert_eq!(bw2.last_now, 110_000_000);
        assert_eq!(bw_step2, 0);
        // Transient `0` at `park_point` entry while the outer caller already holds a valid 100 ms
        // watermark preserves that floor instead of pinning sleep-only, charging only real progress
        // past 100 ms.
        let tz0 = wait_budget_start(10_000_000, 0, 100_000_000);
        assert_eq!(tz0.last_now, 100_000_000);
        let (tz1, tz_step1) = park_point_next_step(tz0, 105_000_000, 0, 0);
        assert_eq!(tz1.rem, 5_000_000);
        assert_eq!(tz1.last_now, 105_000_000);
        assert_eq!(tz_step1, 5_000_000);
        Ok(())
    });
}
