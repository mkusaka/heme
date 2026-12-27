//! Translated from `std.tests.perf`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn parse_statm_resident_extracts_second_field_and_rejects_malformed_or_overflowing_input() {
    rt::testing::check(|| {
        assert!((rt::perf::statm_from_str("671 410 384 1 0 89 0\n") == Some(410)));
        assert!((rt::perf::statm_from_str("  1024\t999999  12\n") == Some(999999)));
        assert!((rt::perf::statm_from_str("5 42") == Some(42)));
        assert!((rt::perf::statm_from_str("1 18446744073709551615 0") == Some(rt::perf::U64_MAX)));
        assert!((rt::perf::statm_from_str("1 18446744073709551616 0") == None));
        assert!((rt::perf::statm_from_str("") == None));
        assert!((rt::perf::statm_from_str("671\n") == None));
        assert!((rt::perf::statm_from_str("671   ") == None));
        assert!((rt::perf::statm_from_str("671 41x 0") == None));
        assert!((rt::perf::statm_from_str("abc 410 0") == None));
        assert!((rt::perf::statm_from_str("671 -5 0") == None));
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn rss_bytes_and_peak_rss_bytes_return_positive_byte_counts_and_reflect_touched_memory() {
    rt::testing::check(|| {
        let cur0: Option<u64> = rt::perf::rss_bytes();
        let peak0: Option<u64> = rt::perf::peak_rss_bytes();
        let c0: u64 = match cur0 {
            Some(value) => value,
            None => 0,
        };
        let p0: u64 = match peak0 {
            Some(value) => value,
            None => 0,
        };
        assert!(c0 > 0);
        assert!(p0 > 0);
        // Allocate and touch 4 MiB across distinct pages so the OS maps resident memory.
        // Allocate and touch 4 MiB across distinct pages so the OS maps resident memory.
        let mut big: Vec<u8> = Vec::with_capacity(4_194_304);
        for i in 0..4_194_304u64 {
            big.push((i & 255) as u8);
        }
        let sink: u8 = std::hint::black_box::<u8>(big[4_194_303]);
        assert_eq!(sink, 255);
        let p1: u64 = rt::perf::peak_rss_bytes().unwrap_or(0);
        assert!(p1 >= p0);
        assert!(p1 >= 4_194_304);
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn host_loadavg_1m_returns_a_non_negative_finite_load_average_on_posix() {
    rt::testing::check(|| {
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            let got: Option<f64> = rt::perf::host_loadavg_1m();
            match got {
                Some(value) => {
                    assert!(value >= 0.0 && value < 1.0 / 0.0);
                }
                None => {
                    assert!(false);
                }
            }
        };
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn scale_perf_delta_scales_multiplexed_counters_and_rejects_unscheduled_dr_0() {
    rt::testing::check(|| {
        let b = Some(PerfScaledCount {
            value: 100,
            time_enabled: 1000,
            time_running: 1000,
        });
        let unmux = Some(PerfScaledCount {
            value: 350,
            time_enabled: 2000,
            time_running: 2000,
        });
        assert!((rt::perf::scale_perf_delta(unmux, b) == Some(250)));
        let mux = Some(PerfScaledCount {
            value: 600,
            time_enabled: 3000,
            time_running: 2000,
        });
        assert!((rt::perf::scale_perf_delta(mux, b) == Some(1000)));
        let idle = Some(PerfScaledCount {
            value: 100,
            time_enabled: 2000,
            time_running: 1000,
        });
        assert!((rt::perf::scale_perf_delta(idle, b) == None));
        let reg = Some(PerfScaledCount {
            value: 50,
            time_enabled: 2000,
            time_running: 2000,
        });
        assert!((rt::perf::scale_perf_delta(reg, b) == None));
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn perf_self_fd_release_saturates_at_zero_instead_of_underflowing_to_u32_max() {
    rt::testing::check(|| {
        // Over-release from 0 must keep counter at 0 so full cap (16) can still be acquired.
        // Over-release from 0 must keep counter at 0 so full cap (16) can still be acquired.
        rt::rt::perf_self_fd_release(1);
        rt::rt::perf_self_fd_release(100);
        rt::rt::perf_self_fd_release(u32::MAX);
        assert!(rt::rt::perf_self_fd_try_acquire(16));
        assert!(!rt::rt::perf_self_fd_try_acquire(1));
        // Over-release past the held count also saturates at 0.
        // Over-release past the held count also saturates at 0.
        rt::rt::perf_self_fd_release(64);
        assert!(rt::rt::perf_self_fd_try_acquire(16));
        rt::rt::perf_self_fd_release(16);
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn mux_residency_pct_and_is_full_mux_cover_absent_zero_partial_full_over_and_u64_max() {
    rt::testing::check(|| {
        assert!(matches!(rt::perf::mux_residency_pct(None, None), None));
        assert!(matches!(rt::perf::mux_residency_pct(Some(100), None), None));
        assert!(matches!(rt::perf::mux_residency_pct(None, Some(100)), None));
        assert!(!rt::perf::is_full_mux(None, None));
        assert!(!rt::perf::is_full_mux(Some(100), None));
        assert!(!rt::perf::is_full_mux(None, Some(100)));
        assert!(matches!(
            rt::perf::mux_residency_pct(Some(0), Some(0)),
            None
        ));
        assert!(matches!(
            rt::perf::mux_residency_pct(Some(0), Some(5)),
            None
        ));
        assert!(!rt::perf::is_full_mux(Some(0), Some(0)));
        assert!(!rt::perf::is_full_mux(Some(0), Some(5)));
        assert!(rt::perf::mux_residency_pct(Some(100), Some(100)) == Some(100.0));
        assert!(rt::perf::is_full_mux(Some(100), Some(100)));
        assert!(rt::perf::mux_residency_pct(Some(100), Some(50)) == Some(50.0));
        assert!(!rt::perf::is_full_mux(Some(100), Some(50)));
        assert!(rt::perf::mux_residency_pct(Some(100), Some(99)) == Some(99.0));
        assert!(!rt::perf::is_full_mux(Some(100), Some(99)));
        assert!(rt::perf::mux_residency_pct(Some(100), Some(0)) == Some(0.0));
        assert!(!rt::perf::is_full_mux(Some(100), Some(0)));
        assert!(rt::perf::mux_residency_pct(Some(100), Some(105)) == Some(100.0));
        assert!(rt::perf::is_full_mux(Some(100), Some(105)));
        // Large u64 values do not overflow; is_full_mux compares exact integers rather than rounded f64.
        // Large u64 values do not overflow; is_full_mux compares exact integers rather than rounded f64.
        let top: u64 = u64::MAX;
        assert!(rt::perf::mux_residency_pct(Some(top), Some(top)) == Some(100.0));
        assert!(rt::perf::is_full_mux(Some(top), Some(top)));
        assert!(!rt::perf::is_full_mux(Some(top), Some(top - 10)));
        let near_pct: Option<f64> = rt::perf::mux_residency_pct(Some(top), Some(top - 10));
        assert!(matches!(near_pct, Some(v) if v >= 0.0 && v <= 100.0 && v.is_finite()));
        let half_pct: Option<f64> = rt::perf::mux_residency_pct(Some(top), Some(top / 2));
        assert!(matches!(half_pct, Some(v) if v > 49.999 && v < 50.001));
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn hwextended_diff_selects_worst_residency_across_counters_without_overflow_or_hiding_dr_0() {
    rt::testing::check(|| {
        let none: Option<PerfScaledCount> = None;
        let empty = rt::perf::test_ext_snap(none, none, none, none, none);
        let d_empty = rt::HwExtended::diff(empty, empty);
        assert!(matches!(d_empty.time_enabled, None) && matches!(d_empty.time_running, None));
        assert!(!rt::perf::is_full_mux(
            d_empty.time_enabled,
            d_empty.time_running
        ));
        // Zero delta_enabled yields None rather than fabricating 0 or 100%.
        // Zero delta_enabled yields None rather than fabricating 0 or 100%.
        let still = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 10,
                time_enabled: 500,
                time_running: 500,
            }),
            none,
            none,
            none,
            none,
        );
        let d_still = rt::HwExtended::diff(still, still);
        assert!(matches!(d_still.time_enabled, None) && matches!(d_still.time_running, None));
        // Mixed: instructions at 1000/1000 (100%) and cycles at 1000/500 (50%) -> picks (1000, 500).
        // Mixed: instructions at 1000/1000 (100%) and cycles at 1000/500 (50%) -> picks (1000, 500).
        let b_mix = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 100,
                time_enabled: 1000,
                time_running: 1000,
            }),
            Some(PerfScaledCount {
                value: 200,
                time_enabled: 1000,
                time_running: 1000,
            }),
            none,
            none,
            none,
        );
        let a_mix = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 500,
                time_enabled: 2000,
                time_running: 2000,
            }),
            Some(PerfScaledCount {
                value: 400,
                time_enabled: 2000,
                time_running: 1500,
            }),
            none,
            none,
            none,
        );
        let d_mix = rt::HwExtended::diff(a_mix, b_mix);
        assert!(d_mix.time_enabled == Some(1000));
        assert!(d_mix.time_running == Some(500));
        assert!(rt::perf::mux_residency_pct(d_mix.time_enabled, d_mix.time_running) == Some(50.0));
        assert!(!rt::perf::is_full_mux(
            d_mix.time_enabled,
            d_mix.time_running
        ));
        // Regressed counter (after < before) is ignored in favor of valid full-mux counter.
        // Regressed counter (after < before) is ignored in favor of valid full-mux counter.
        let b_reg = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 10,
                time_enabled: 100,
                time_running: 100,
            }),
            Some(PerfScaledCount {
                value: 100,
                time_enabled: 100,
                time_running: 100,
            }),
            Some(PerfScaledCount {
                value: 10,
                time_enabled: 500,
                time_running: 500,
            }),
            Some(PerfScaledCount {
                value: 10,
                time_enabled: 100,
                time_running: 500,
            }),
            none,
        );
        let a_reg = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 50,
                time_enabled: 600,
                time_running: 600,
            }),
            Some(PerfScaledCount {
                value: 50,
                time_enabled: 600,
                time_running: 100,
            }),
            Some(PerfScaledCount {
                value: 20,
                time_enabled: 400,
                time_running: 500,
            }),
            Some(PerfScaledCount {
                value: 20,
                time_enabled: 600,
                time_running: 400,
            }),
            none,
        );
        let d_reg = rt::HwExtended::diff(a_reg, b_reg);
        assert!(d_reg.time_enabled == Some(500));
        assert!(d_reg.time_running == Some(500));
        assert!(rt::perf::is_full_mux(
            d_reg.time_enabled,
            d_reg.time_running
        ));
        // Unscheduled counter (de > 0, dr == 0) is reported as worst residency (de, 0), not hidden.
        // Unscheduled counter (de > 0, dr == 0) is reported as worst residency (de, 0), not hidden.
        let b_zero = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 10,
                time_enabled: 100,
                time_running: 100,
            }),
            none,
            none,
            none,
            Some(PerfScaledCount {
                value: 5,
                time_enabled: 100,
                time_running: 100,
            }),
        );
        let a_zero = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 90,
                time_enabled: 900,
                time_running: 900,
            }),
            none,
            none,
            none,
            Some(PerfScaledCount {
                value: 5,
                time_enabled: 350,
                time_running: 100,
            }),
        );
        let d_zero = rt::HwExtended::diff(a_zero, b_zero);
        assert!(matches!(d_zero.stlf_stalls, None));
        assert!(d_zero.time_enabled == Some(250));
        assert!(d_zero.time_running == Some(0));
        assert!(rt::perf::mux_residency_pct(d_zero.time_enabled, d_zero.time_running) == Some(0.0));
        assert!(!rt::perf::is_full_mux(
            d_zero.time_enabled,
            d_zero.time_running
        ));
        // Exact 128-bit comparison near u64::MAX: (MAX, MAX - 1) vs (MAX - 1, MAX - 2) share the same
        // high 64-bit product word and differ by 1 in the low word; (MAX - 2) / (MAX - 1) is strictly smaller.
        // Exact 128-bit comparison near u64::MAX: (MAX, MAX - 1) vs (MAX - 1, MAX - 2) share the same
        // high 64-bit product word and differ by 1 in the low word; (MAX - 2) / (MAX - 1) is strictly smaller.
        let top: u64 = u64::MAX;
        let b_big = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 0,
                time_enabled: 0,
                time_running: 0,
            }),
            Some(PerfScaledCount {
                value: 0,
                time_enabled: 0,
                time_running: 0,
            }),
            Some(PerfScaledCount {
                value: 0,
                time_enabled: 0,
                time_running: 0,
            }),
            none,
            none,
        );
        let a_big = rt::perf::test_ext_snap(
            Some(PerfScaledCount {
                value: 1,
                time_enabled: top,
                time_running: top,
            }),
            Some(PerfScaledCount {
                value: 1,
                time_enabled: top,
                time_running: top - 1,
            }),
            Some(PerfScaledCount {
                value: 1,
                time_enabled: top - 1,
                time_running: top - 2,
            }),
            none,
            none,
        );
        let d_big = rt::HwExtended::diff(a_big, b_big);
        assert!(d_big.time_enabled == Some(top - 1));
        assert!(d_big.time_running == Some(top - 2));
        assert!(!rt::perf::is_full_mux(
            d_big.time_enabled,
            d_big.time_running
        ));
        // HwExtended JSON omitting residency fields defaults them to Option.None.
        // HwExtended JSON omitting residency fields defaults them to Option.None.
        let min_ext: HwExtended = rt::json::decode::<HwExtended>("{\"be_dispatch_width\":6}")?;
        assert!(
            min_ext.be_dispatch_width == 6
                && matches!(min_ext.time_enabled, None)
                && matches!(min_ext.time_running, None)
        );
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn parse_proc_status_vmhwm_line_parses_kib_to_bytes_and_rejects_invalid_lines() {
    rt::testing::check(|| {
        let (b1, n1) = rt::perf::perf_test_line_buf("VmHWM:\t    1688 kB");
        assert!(rt::perf::parse_proc_status_vmhwm_line(b1, n1) == Some(1_728_512));
        let (b2, n2) = rt::perf::perf_test_line_buf("VmHWM: 65536 kB  \r");
        assert!(rt::perf::parse_proc_status_vmhwm_line(b2, n2) == Some(67_108_864));
        let (b_max, n_max) = rt::perf::perf_test_line_buf("VmHWM:\t18014398509481983 kB");
        assert!(
            rt::perf::parse_proc_status_vmhwm_line(b_max, n_max)
                == Some(18_014_398_509_481_983 * 1024)
        );
        for &bad in [
            "",
            "VmHWM:",
            "VmRSS:\t    1688 kB",
            "VmPeak:\t   1688 kB",
            "VmHWM:\t       0 kB",
            "VmHWM:\t1688kB",
            "VmHWM:\t1688 MB",
            "VmHWM:\t1688 B",
            "VmHWM:\t1688 kb",
            "VmHWM:\t1688 kB extra",
            "VmHWM:\t kB",
            "VmHWM:\t-10 kB",
            "VmHWM:\t12a kB",
            "VmHWM:\t18014398509481984 kB",
            "VmHWM:\t99999999999999999999999 kB",
        ]
        .iter()
        {
            let (bb, nb) = rt::perf::perf_test_line_buf(bad);
            assert!(matches!(
                rt::perf::parse_proc_status_vmhwm_line(bb, nb),
                None
            ));
        }
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn scan_proc_status_chunk_handles_chunk_splits_long_lines_and_eof_without_newline() {
    rt::testing::check(|| {
        let mut long_groups: Str = Str::lit("Groups:\t");
        for _i in 0u64..80 {
            long_groups.push_str("1000 ");
        }
        let body: Str = rt::text(&[
            &"Name:\tbench_bin\n",
            &long_groups,
            &"\nVmPeak:\t    9456 kB\nVmHWM:\t    4096 kB\nVmRSS:\t    2048 kB\n",
        ]);
        assert!(rt::perf::perf_test_scan_str_split(&body, 0) == Some(4_194_304));
        // Split across every byte around the VmHWM line to cover mid-key, mid-number, and mid-unit boundaries.
        // Split across every byte around the VmHWM line to cover mid-key, mid-number, and mid-unit boundaries.
        let key_at: u64 = rt::text::find(&body, "VmHWM:").unwrap_or(0);
        assert!(key_at > 128);
        for off in 0u64..24 {
            assert!(rt::perf::perf_test_scan_str_split(&body, key_at + off) == Some(4_194_304));
        }
        // EOF with no trailing newline still resolves VmHWM.
        // EOF with no trailing newline still resolves VmHWM.
        assert!(
            rt::perf::perf_test_scan_str_split("Name:\tchild\nVmHWM:\t    2048 kB", 15)
                == Some(2_097_152)
        );
        // Missing VmHWM returns None.
        // Missing VmHWM returns None.
        assert!(matches!(
            rt::perf::perf_test_scan_str_split("Name:\tchild\nVmRSS:\t    2048 kB\n", 10),
            None
        ));
        // An overlong VmHWM line (>128 bytes) is safely discarded without corrupting later lines.
        // An overlong VmHWM line (>128 bytes) is safely discarded without corrupting later lines.
        let mut overlong: Str = Str::lit("VmHWM:\t");
        for _j in 0u64..130 {
            overlong.push_str(" ");
        }
        overlong.push_str("1024 kB\nVmRSS:\t    1024 kB\n");
        assert!(matches!(
            rt::perf::perf_test_scan_str_split(&overlong, 64),
            None
        ));
        Ok(())
    });
}

// std/perf_tests.blood
#[test]
#[cfg(test)]
fn linux_proc_vmhwm_bytes_returns_live_positive_peak_rss_and_retains_peak_after_drop() {
    rt::testing::check(|| {
        if !cfg!(target_os = "linux") {
            return Ok(());
        }
        let hwm0: u64 = rt::perf::linux_proc_vmhwm_bytes().unwrap_or(0);
        assert!(hwm0 > 0);
        {
            // Touch 10 MiB and drop it before measuring; 2 MiB headroom covers Linux rss_stat batching.
            // Touch 10 MiB and drop it before measuring; 2 MiB headroom covers Linux rss_stat batching.
            let mut buf: Vec<u8> = Vec::with_capacity(10_485_760);
            for i in 0u64..10_485_760 {
                buf.push((i & 255) as u8);
            }
            let sink: u8 = std::hint::black_box::<u8>(buf[10_485_759]);
            assert_eq!(sink, 255);
        }
        let peak_after: u64 = rt::perf::peak_rss_bytes().unwrap_or(0);
        assert!(peak_after >= 8_388_608);
        Ok(())
    });
}
