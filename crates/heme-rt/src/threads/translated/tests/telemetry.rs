use crate::threads::translated::os;
#[allow(unused_imports)]
use crate::threads::translated::tests::shim3::{cgroup_fifo_sys, rt, *};
use crate::threads::translated::*;
use crate::threads::translated::{BlockKind, BlockToken};

pub fn cpu_max_is(s: &str, quota: u64, period: u64) -> bool {
    let (q, p) = parse_cgroup_cpu_max(s);
    q == quota && p == period
}

pub fn cpu_stat_is(s: &str, nr: u64, us: u64) -> bool {
    let (a, b) = parse_cgroup_cpu_stat(s);
    a == nr && b == us
}

pub fn proc_stat_is(s: &str, total: u64, steal: u64) -> bool {
    let (t, st) = parse_proc_stat_cpu_totals(s);
    t == total && st == steal
}

pub fn entitlement_is(snap: &TelemetrySnapshot, p: u32, c_pm: u32) -> bool {
    let (pe, ce) = effective_entitlement(snap);
    pe == p && ce == c_pm
}

#[test]
fn parse_cgroup_cpu_max_reads_quotas_max_defaults_and_refuses_malformed_input_as_unlimited() {
    rt::testing::check(|| {
        assert!(cpu_max_is("max 100000", 0, 100000));
        assert!(cpu_max_is("max 100000\n", 0, 100000));
        assert!(cpu_max_is("max", 0, 100000));
        assert!(cpu_max_is("max 50000", 0, 50000));
        assert!(cpu_max_is("150000 100000", 150000, 100000));
        assert!(cpu_max_is("200000 100000\n", 200000, 100000));
        assert!(cpu_max_is("  230000\t100000  \r\n", 230000, 100000));
        assert!(cpu_max_is("150000", 150000, 100000));
        assert!(cpu_max_is("150000\n", 150000, 100000));
        assert!(cpu_max_is("", 0, 100000));
        assert!(cpu_max_is("\n", 0, 100000));
        assert!(cpu_max_is("abc 100000", 0, 100000));
        assert!(cpu_max_is("maxx 100000", 0, 100000));
        assert!(cpu_max_is("150000x 100000", 0, 100000));
        assert!(cpu_max_is("150000 100000 7", 0, 100000));
        assert!(cpu_max_is("150000 0", 0, 100000));
        assert!(cpu_max_is("0 100000", 0, 100000));
        assert!(cpu_max_is("-1 100000", 0, 100000));
        assert!(cpu_max_is("150000 abc", 0, 100000));
        assert!(cpu_max_is("99999999999999999999999 100000", 0, 100000));
        assert!(cpu_max_is("150000 99999999999999999999999", 0, 100000));
        assert!(cpu_max_is(
            "18446744073709551615 100000",
            18446744073709551615,
            100000
        ));
        assert!(cpu_max_is("18446744073709551616 100000", 0, 100000));
        Ok(())
    });
}

#[test]
fn parse_cgroup_cpu_stat_reads_exact_keys_and_zeroes_absent_malformed_and_overflowing_values() {
    rt::testing::check(|| {
        let stat = "usage_usec 81234567\nuser_usec 61234567\nsystem_usec 20000000\nnr_periods 4200\nnr_throttled 731\nthrottled_usec 9182736\nnr_bursts 0\nburst_usec 0\n";
        assert!(cpu_stat_is(stat, 731, 9182736));
        assert_eq!(parse_cgroup_stat_field(stat, "nr_periods"), 4200);
        assert_eq!(parse_cgroup_stat_field(stat, "nr_bursts"), 0);
        assert_eq!(parse_cgroup_stat_field(stat, "missing"), 0);
        assert_eq!(parse_cgroup_stat_field(stat, ""), 0);
        assert!(cpu_stat_is("", 0, 0));
        assert!(cpu_stat_is("usage_usec 5\n", 0, 0));
        assert!(cpu_stat_is(
            "nr_throttled_extra 5\nnr_throttled 7\nthrottled_usec 9",
            7,
            9
        ));
        assert!(cpu_stat_is("nr_throttled abc\nthrottled_usec 12\n", 0, 12));
        assert!(cpu_stat_is("nr_throttled 3 4\nthrottled_usec 12\n", 0, 12));
        assert!(cpu_stat_is(
            "nr_throttled\nthrottled_usec 99999999999999999999999\n",
            0,
            0
        ));
        assert!(cpu_stat_is("nr_throttled 2\r\nthrottled_usec 3\r\n", 2, 3));
        assert!(cpu_stat_is(
            "nr_throttled\t4\nthrottled_usec   8   \n",
            4,
            8
        ));
        assert!(cpu_stat_is("nr_throttled 1\nthrottled_usec 2", 1, 2));
        Ok(())
    });
}

#[test]
fn parse_cgroup_pids_max_reads_counts_and_treats_max_malformed_and_overflow_as_unlimited() {
    rt::testing::check(|| {
        assert_eq!(parse_cgroup_pids_max("max\n"), 0);
        assert_eq!(parse_cgroup_pids_max("max"), 0);
        assert_eq!(parse_cgroup_pids_max("128\n"), 128);
        assert_eq!(parse_cgroup_pids_max("  64 \n"), 64);
        assert_eq!(parse_cgroup_pids_max("12a"), 0);
        assert_eq!(parse_cgroup_pids_max(""), 0);
        assert_eq!(parse_cgroup_pids_max("-1"), 0);
        assert_eq!(parse_cgroup_pids_max("12 13"), 0);
        assert_eq!(parse_cgroup_pids_max("maximum"), 0);
        assert_eq!(parse_cgroup_pids_max("99999999999999999999999"), 0);
        assert_eq!(parse_cgroup_pids_max("0\n"), 1);
        assert_eq!(parse_cgroup_u64("10\n"), 10);
        assert_eq!(parse_cgroup_u64("0\n"), 0);
        assert_eq!(parse_cgroup_u64("max"), 0);
        assert_eq!(parse_cgroup_u64("7 8"), 0);
        Ok(())
    });
}

#[test]
fn parse_psi_some_avg10_bp_reads_basis_points_from_the_some_line_and_clamps_or_zeroes_the_rest() {
    rt::testing::check(|| {
        let psi = "some avg10=12.34 avg60=1.00 avg300=0.50 total=12345\nfull avg10=3.00 avg60=0.00 avg300=0.00 total=99\n";
        assert_eq!(parse_psi_some_avg10_bp(psi), 1234);
        assert_eq!(
            parse_psi_some_avg10_bp("full avg10=50.00 avg60=0.00\nsome avg10=1.23 avg60=0.00\n"),
            123
        );
        assert_eq!(
            parse_psi_some_avg10_bp("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n"),
            0
        );
        assert_eq!(
            parse_psi_some_avg10_bp("some avg10=100.00 avg60=0.00"),
            10000
        );
        assert_eq!(
            parse_psi_some_avg10_bp("some avg10=250.00 avg60=0.00"),
            10000
        );
        assert_eq!(parse_psi_some_avg10_bp("some avg10=5.5 avg60=0.00"), 550);
        assert_eq!(parse_psi_some_avg10_bp("some avg10=7 avg60=0.00"), 700);
        assert_eq!(parse_psi_some_avg10_bp("some avg10=0.125"), 12);
        assert_eq!(parse_psi_some_avg10_bp("some avg60=1.00 avg10=2.50"), 250);
        assert_eq!(parse_psi_some_avg10_bp("garbage"), 0);
        assert_eq!(parse_psi_some_avg10_bp(""), 0);
        assert_eq!(parse_psi_some_avg10_bp("some avg10=abc avg60=0.00"), 0);
        assert_eq!(parse_psi_some_avg10_bp("some avg10=1.2x avg60=0.00"), 0);
        assert_eq!(parse_psi_some_avg10_bp("some avg60=1.00"), 0);
        assert_eq!(parse_psi_some_avg10_bp("somewhere avg10=9.00"), 0);
        assert_eq!(
            parse_psi_some_avg10_bp("some avg10=99999999999999999999999.00"),
            0
        );
        assert_eq!(parse_psi_some_avg10_bp("some avg10="), 0);
        assert_eq!(parse_psi_some_avg10_bp("some avg60=1.00\r\n"), 0);
        assert_eq!(
            parse_psi_some_avg10_bp("some avg60=1.00 \r avg10=2.00\r\n"),
            200
        );
        assert_eq!(
            parse_psi_some_avg10_bp("some avg10=1.50\r\nfull avg10=9.00\r\n"),
            150
        );
        assert_eq!(parse_psi_some_avg10_bp("some \t\r "), 0);
        Ok(())
    });
}

#[test]
fn parse_proc_stat_cpu_totals_sums_the_aggregate_cpu_line_and_steal_permille_diffs_two_readings() {
    rt::testing::check(|| {
        let stat = "cpu  100 20 30 400 10 5 5 30 7 0\ncpu0 50 10 15 200 5 2 3 15 0 0\nintr 1 2 3\n";
        assert!(proc_stat_is(stat, 600, 30));
        assert!(proc_stat_is("intr 1 2\ncpu  1 2 3 4\n", 10, 0));
        assert!(proc_stat_is("cpu0 1 2 3\n", 0, 0));
        assert!(proc_stat_is("", 0, 0));
        assert!(proc_stat_is("cpu\n", 0, 0));
        assert!(proc_stat_is("cpu  1 x 3\n", 0, 0));
        assert!(proc_stat_is("cpu  18446744073709551615 1\n", 0, 0));
        assert!(proc_stat_is("cpu  99999999999999999999999 1\n", 0, 0));
        assert!(proc_stat_is("cpu  1 2 3 4 5 6 7 8\r\n", 36, 8));
        assert_eq!(steal_permille(600, 30, 1600, 430), 400);
        assert_eq!(steal_permille(600, 30, 600, 30), 0);
        assert_eq!(steal_permille(600, 30, 500, 10), 0);
        assert_eq!(steal_permille(0, 0, 10, 50), 1000);
        assert_eq!(
            steal_permille(0, 0, 18446744073709551615, 18446744073709551615),
            1000
        );
        let prev = TelemetrySnapshot {
            cpu_total_ticks: 600,
            cpu_steal_ticks: 30,
            now_ns: 0,
            logical_cpus: 1,
            perf_cpus: 0,
            quota_us: 0,
            period_us: 100_000,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            psi_some_avg10_bp: 0,
            pids_max: 0,
            pids_current: 0,
            proc_cpu_ns: 0,
            cpu_steal_pm: 0,
            mem_pressure_high: false,
            jobserver_ceiling: 0,
        };
        let mut cur = TelemetrySnapshot {
            cpu_total_ticks: 1600,
            cpu_steal_ticks: 130,
            now_ns: 0,
            logical_cpus: 1,
            perf_cpus: 0,
            quota_us: 0,
            period_us: 100_000,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            psi_some_avg10_bp: 0,
            pids_max: 0,
            pids_current: 0,
            proc_cpu_ns: 0,
            cpu_steal_pm: 0,
            mem_pressure_high: false,
            jobserver_ceiling: 0,
        };
        cur.set_steal_since(&prev);
        assert_eq!(cur.cpu_steal_pm, 100);
        Ok(())
    });
}

#[test]
fn telemetry_mul_div_and_telemetry_sub_sat_saturate_instead_of_trapping() {
    rt::testing::check(|| {
        assert_eq!(telemetry_mul_div(150000, 1000, 100000), 1500);
        assert_eq!(telemetry_mul_div(7, 3, 0), 0);
        assert_eq!(
            telemetry_mul_div(18446744073709551615, 1000, 1),
            18446744073709551615
        );
        assert_eq!(
            telemetry_mul_div(18446744073709551615, 1000, 1000),
            18446744073709551615
        );
        assert_eq!(
            telemetry_mul_div(18446744073709551615, 2, 4),
            9223372036854775807
        );
        assert_eq!(
            telemetry_mul_div(2, 18446744073709551615, 3),
            12297829382473034410
        );
        assert_eq!(
            telemetry_mul_div(3, 9223372036854775808, 18446744073709551615),
            1
        );
        assert_eq!(
            telemetry_mul_div(
                18446744073709551615,
                18446744073709551615,
                18446744073709551615
            ),
            18446744073709551615
        );
        assert_eq!(
            telemetry_mul_div(18446744073709551615, 18446744073709551615, 1),
            18446744073709551615
        );
        assert_eq!(
            telemetry_mul_div(1099511627776, 1099511627776, 1073741824),
            1125899906842624
        );
        assert_eq!(
            telemetry_mul_div(4294967296, 4294967296, 18446744073709551615),
            1
        );
        assert_eq!(
            telemetry_mul_div(u64::MAX, u64::MAX, u64::MAX - 1),
            u64::MAX
        );
        assert_eq!(
            telemetry_mul_div(u64::MAX, 9223372036854775809, u64::MAX),
            9223372036854775809
        );
        assert_eq!(telemetry_mul_div(0, u64::MAX, u64::MAX), 0);
        assert!(telemetry_ratio_lt(100000, 100000, 100001, 100000));
        assert!(!telemetry_ratio_lt(100001, 100000, 100000, 100000));
        assert!(!telemetry_ratio_lt(150000, 100000, 300000, 200000));
        assert!(telemetry_ratio_lt(
            18446744073709551614,
            18446744073709551615,
            1,
            1
        ));
        assert!(telemetry_ratio_lt(
            4294967296, 4294967296, 4294967297, 4294967296
        ));
        assert_eq!(telemetry_sub_sat(5, 9), 0);
        assert_eq!(telemetry_sub_sat(9, 5), 4);
        Ok(())
    });
}

#[test]
fn effective_entitlement_rounds_fractional_quotas_up_and_honours_perf_cores_slots_and_leases() {
    rt::testing::check(|| {
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            16,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                now_ns: 0,
                perf_cpus: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            16,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                quota_us: 100001,
                period_us: 100000,
                now_ns: 0,
                perf_cpus: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            2,
            1000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                quota_us: 1600000,
                period_us: 100000,
                now_ns: 0,
                perf_cpus: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            16,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                quota_us: 1600001,
                period_us: 100000,
                now_ns: 0,
                perf_cpus: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            16,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 200000,
                period_us: 100000,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            2,
            2000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 150000,
                period_us: 100000,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            2,
            1500
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 230000,
                period_us: 100000,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            3,
            2300
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 50000,
                period_us: 100000,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            1,
            500
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 1,
                period_us: 1000000,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            1,
            1
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 150000,
                period_us: 0,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            2,
            1500
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                quota_us: 18446744073709551615,
                period_us: 1,
                now_ns: 0,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            16,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 10,
                perf_cpus: 8,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            8,
            8000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 10,
                perf_cpus: 0,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            10,
            10000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 512,
                perf_cpus: 512,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            256,
            256000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 0,
                perf_cpus: 0,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false,
                jobserver_ceiling: 0
            },
            1,
            1000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                jobserver_ceiling: 4,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false
            },
            4,
            16000
        ));
        assert!(entitlement_is(
            &TelemetrySnapshot {
                logical_cpus: 16,
                perf_cpus: 16,
                jobserver_ceiling: 64,
                now_ns: 0,
                quota_us: 0,
                period_us: 100_000,
                nr_periods: 0,
                nr_throttled: 0,
                throttled_us: 0,
                psi_some_avg10_bp: 0,
                pids_max: 0,
                pids_current: 0,
                proc_cpu_ns: 0,
                cpu_total_ticks: 0,
                cpu_steal_ticks: 0,
                cpu_steal_pm: 0,
                mem_pressure_high: false
            },
            16,
            16000
        ));
        Ok(())
    });
}

#[test]
fn hard_carrier_cap_intersects_16_per_cpu_rlimit_nproc_and_cgroup_pids() {
    rt::testing::check(|| {
        assert_eq!(hard_carrier_cap(16, 0, 0, 0), 256);
        assert_eq!(hard_carrier_cap(64, 0, 0, 0), 1024);
        assert_eq!(hard_carrier_cap(0, 0, 0, 0), 256);
        assert_eq!(hard_carrier_cap(16, 4096, 0, 0), 256);
        assert_eq!(hard_carrier_cap(16, 400, 0, 0), 100);
        assert_eq!(hard_carrier_cap(16, 18446744073709551615, 0, 0), 256);
        assert_eq!(hard_carrier_cap(16, 3, 0, 0), 1);
        assert_eq!(hard_carrier_cap(16, 0, 128, 10), 32);
        assert_eq!(hard_carrier_cap(16, 0, 128, 100), 14);
        assert_eq!(hard_carrier_cap(16, 0, 128, 127), 1);
        assert_eq!(hard_carrier_cap(16, 0, 128, 200), 1);
        assert_eq!(hard_carrier_cap(16, 100, 128, 10), 25);
        assert_eq!(hard_carrier_cap(4294967295, 0, 0, 0), 4294967295);
        assert_eq!(hard_carrier_cap(16, 0, 1, 10), 1);
        assert_eq!(hard_carrier_cap(64, 0, 4096, 3496), 300);
        assert_eq!(pids_carrier_bound(0, 5), 18446744073709551615);
        assert_eq!(pids_carrier_bound(4096, 100), 1024);
        assert_eq!(pids_carrier_bound(4096, 3496), 300);
        assert_eq!(pids_carrier_bound(4096, 5000), 1);
        assert_eq!(pids_carrier_bound(1, 0), 1);
        assert_eq!(pids_carrier_bound(2, 0), 1);
        assert_eq!(pids_carrier_bound(3, 0), 1);
        assert_eq!(pids_carrier_bound(3, 3), 1);
        assert_eq!(pids_carrier_bound(1, 5), 1);
        assert_eq!(pids_carrier_bound(100, 96), 2);
        assert_eq!(pids_carrier_bound(100, 97), 1);
        assert_eq!(pids_carrier_bound(100, 98), 1);
        assert_eq!(pids_carrier_bound(100, 99), 1);
        assert_eq!(pids_carrier_bound(100, 100), 1);
        assert_eq!(pids_carrier_bound(100, 200), 1);
        let mut prev = pids_carrier_bound(100, 0);
        for cur in 1u64..110 {
            let bound = pids_carrier_bound(100, cur);
            assert!(bound >= 1 && bound <= prev);
            prev = bound;
        }
        Ok(())
    });
}

pub(crate) fn telemetry_parsers_zero_alloc(
    cpu_max: &str,
    cpu_stat: &str,
    psi: &str,
    proc_stat: &str,
) -> bool {
    let _budget = AllocBudget::new(0);
    let (v, end, ok) = telemetry_scan_u64("  12345x", 2);
    let (_, ov_end, ov_ok) = telemetry_scan_u64("99999999999999999999999", 0);
    let (q, p) = parse_cgroup_cpu_max(cpu_max);
    let (mq, mp) = parse_cgroup_cpu_max("max 50000\n");
    let (nr, us) = parse_cgroup_cpu_stat(cpu_stat);
    let (total, steal) = parse_proc_stat_cpu_totals(proc_stat);
    ok && v == 12345
        && end == 7
        && !ov_ok
        && ov_end == 23
        && q == 150000
        && p == 100000
        && mq == 0
        && mp == 50000
        && parse_cgroup_stat_field(cpu_stat, "nr_periods") == 4200
        && parse_cgroup_stat_field(cpu_stat, "missing") == 0
        && nr == 731
        && us == 9182736
        && parse_cgroup_u64("  42\n") == 42
        && parse_cgroup_u64("max") == 0
        && parse_cgroup_pids_max("  128 \n") == 128
        && parse_cgroup_pids_max("max\n") == 0
        && parse_psi_some_avg10_bp(psi) == 1234
        && total == 600
        && steal == 30
}

pub(crate) fn telemetry_math_zero_alloc(
    prev: &TelemetrySnapshot,
    cur: &mut TelemetrySnapshot,
) -> bool {
    let _budget = AllocBudget::new(0);
    cur.set_steal_since(prev);
    let (p_eff, c_pm) = effective_entitlement(cur);
    telemetry_ratio_lt(100000, 100000, 100001, 100000)
        && !telemetry_ratio_lt(150000, 100000, 300000, 200000)
        && telemetry_mul_div(150000, 1000, 100000) == 1500
        && telemetry_mul_div(u64::MAX, 1000, 1) == u64::MAX
        && telemetry_mul_div(7, 3, 0) == 0
        && telemetry_sub_sat(9, 5) == 4
        && telemetry_sub_sat(5, 9) == 0
        && steal_permille(600, 30, 1600, 430) == 400
        && cur.cpu_steal_pm == 100
        && p_eff == 2
        && c_pm == 2300
        && pids_carrier_bound(4096, 3496) == 300
        && pids_carrier_bound(0, 5) == u64::MAX
        && hard_carrier_cap(16, 100, 128, 10) == 25
        && hard_carrier_cap(64, 0, 4096, 3496) == 300
}

#[test]
fn telemetry_parsers_and_entitlement_math_do_not_allocate_on_the_heap() {
    rt::testing::check(|| {
        let mut cpu_max = Str::new();
        cpu_max.push_str("  150000\t100000  \r\n");
        let mut cpu_stat = Str::new();
        cpu_stat.push_str("usage_usec 81234567\nnr_periods 4200\n");
        cpu_stat.push_str("nr_throttled 731\nthrottled_usec 9182736\n");
        let mut psi = Str::new();
        psi.push_str("full avg10=3.00 avg60=0.00\n");
        psi.push_str("some avg10=12.34 avg60=1.00 avg300=0.50 total=12345\n");
        let mut proc_stat = Str::new();
        proc_stat.push_str("cpu  100 20 30 400 10 5 5 30 7 0\ncpu0 50 10 15 200 5 2 3 15 0 0\n");
        assert!(telemetry_parsers_zero_alloc(
            &cpu_max, &cpu_stat, &psi, &proc_stat
        ));
        let prev = TelemetrySnapshot {
            cpu_total_ticks: 600,
            cpu_steal_ticks: 30,
            now_ns: 0,
            logical_cpus: 1,
            perf_cpus: 0,
            quota_us: 0,
            period_us: 100_000,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            psi_some_avg10_bp: 0,
            pids_max: 0,
            pids_current: 0,
            proc_cpu_ns: 0,
            cpu_steal_pm: 0,
            mem_pressure_high: false,
            jobserver_ceiling: 0,
        };
        let mut cur = TelemetrySnapshot {
            logical_cpus: 16,
            perf_cpus: 12,
            quota_us: 230000,
            period_us: 100000,
            cpu_total_ticks: 1600,
            cpu_steal_ticks: 130,
            jobserver_ceiling: 2,
            now_ns: 0,
            nr_periods: 0,
            nr_throttled: 0,
            throttled_us: 0,
            psi_some_avg10_bp: 0,
            pids_max: 0,
            pids_current: 0,
            proc_cpu_ns: 0,
            cpu_steal_pm: 0,
            mem_pressure_high: false,
        };
        assert!(telemetry_math_zero_alloc(&prev, &mut cur));
        Ok(())
    });
}

/// "telemetry_read_small discards partial bytes when a later read fails"
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn telemetry_read_small_discards_partial_bytes_when_a_later_read_fails() {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    let small = |name: &str| os::telemetry_read_small(path(name));
    let open = |write: bool| {
        std::fs::OpenOptions::new()
            .read(!write)
            .write(write)
            .custom_flags(libc::O_NONBLOCK)
            .open(path("pids.max"))
            .unwrap()
    };
    let name = std::ffi::CString::new(path("pids.max")).unwrap();
    // SAFETY: a name that ends in a zero byte.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    // Keep one nonblocking reader open so the FIFO retains buffered bytes across opens.
    let _reader = open(false);
    // First read consumes "12"; with the writer still open, the second read fails EAGAIN.
    let mut writer = open(true);
    writer.write_all(b"12").unwrap();
    assert_eq!(&*small("pids.max"), "");
    drop(writer);
    // Once the writer closes, reading drains the buffered bytes and stops cleanly at EOF.
    open(true).write_all(b"128\n").unwrap();
    assert_eq!(&*small("pids.max"), "128\n");
    // Regular files read whole, missing paths and directories return "", and files above
    // 4096 bytes keep their 4096-byte prefix (needed for /proc/stat on large hosts).
    std::fs::write(path("small"), "256\n").unwrap();
    assert_eq!(&*small("small"), "256\n");
    assert_eq!(&*small("missing"), "");
    assert_eq!(&*small("."), "");
    std::fs::write(
        path("large"),
        format!("{:x<4112}", "cpu  1 2 3 4 5 6 7 8\n"),
    )
    .unwrap();
    let prefix = small("large");
    assert_eq!(prefix.len(), 4096);
    assert_eq!(parse_proc_stat_cpu_totals(&prefix), (36, 8));
}
