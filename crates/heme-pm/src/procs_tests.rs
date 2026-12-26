//! Blood's tests of the rates between two readings, one for one.
use super::*;
use std::time::{Duration, Instant};

pub fn proc_at(pid: u32, cpu_ns: u64, start: Start) -> Proc {
    let mut p = sample(pid, 1, &format!("p{pid}")).p;
    (p.uid, p.ruid, p.state) = (1000, 1000, State::Running);
    (p.cpu_ns, p.rss, p.start) = (cpu_ns, 1 << 20, start);
    p
}

fn reading(procs: Vec<Proc>, taken: Instant) -> Reading {
    Reading {
        procs,
        taken,
        now: 1000,
        ncpu: 4,
        mem_total: 100 << 20,
        mem_available: Some(60 << 20),
        load: None,
    }
}

#[test]
fn cpu_rate_is_tenths_of_a_percent_of_one_core() {
    let rate = |before: u64, after: u64, gap| share(after.saturating_sub(before), gap);
    assert_eq!(rate(0, 100_000_000, 200_000_000), 500);
    assert_eq!(rate(0, 400_000_000, 200_000_000), 2000);
    assert_eq!(rate(500, 100, 200_000_000), 0);
    assert_eq!(rate(0, 100, 0), 0);
    assert_eq!(share(1, 3), 333);
    assert_eq!(share(5, 0), 0);
}

#[test]
fn tenths_avoid_overflow_preserve_huge_ratios_and_saturate() {
    let m = u64::MAX;
    let lim = m / 1000;
    for (part, whole, want) in [
        (0, 0, 0),
        (5, 0, 0),
        (0, m, 0),
        (1, 3, 333),
        (2, 3, 667),
        (1, 2000, 1),
        (m, m, 1000),
        (m / 2, m, 500),
        (1 << 63, m, 500),
        (lim, m, 1),
        (lim + 1, m, 1),
        (lim, 2000, 9_223_372_036_854_776),
        (m, 1000, m),
        (lim, 1, lim * 1000),
        (lim + 1, 1, m),
        (m, 999, m),
        (m, 1, m),
    ] {
        assert_eq!(share(part, whole), want, "{part} of {whole}");
    }
}

#[test]
fn rows_rate_each_process_against_the_same_pid_and_start_and_a_reused_pid_starts_at_zero() {
    let t = Instant::now();
    let before = [
        proc_at(10, 1_000_000_000, (500, 0)),
        proc_at(11, 0, (500, 0)),
    ];
    let after = [
        proc_at(10, 1_500_000_000, (500, 0)),
        proc_at(11, 9_000_000_000, (900, 0)),
        proc_at(12, 7, (950, 0)),
    ];
    let before = reading(before.into(), t);
    let after = reading(after.into(), t + Duration::from_secs(1));
    let rows = rows(&before, &after, &mut Users::of(&[(1000, "alice")]));
    let cpu: Vec<_> = rows.iter().map(|r| r.cpu).collect();
    assert_eq!(cpu, [500, 0, 0]);
    assert_eq!(rows[0].user, "alice");
    assert_eq!((rows[0].mem, rows[0].elapsed), (10, 500));
    let t = totals(&after, &rows);
    assert_eq!((t.cpu, t.used), (125, 40 << 20));
}

#[test]
fn same_second_pid_reuse_with_different_sub_second_ticks_resets_cpu_rate() {
    let t = Instant::now();
    let later = t + Duration::from_secs(1);
    let before = reading(vec![proc_at(10, 1_000_000_000, (500, 50_000))], t);
    let same = reading(vec![proc_at(10, 1_500_000_000, (500, 50_000))], later);
    let reused = reading(vec![proc_at(10, 1_500_000_000, (500, 60_000))], later);
    let mut users = Users::of(&[(1000, "")]);
    assert_eq!(rows(&before, &same, &mut users)[0].cpu, 500);
    assert_eq!(rows(&before, &reused, &mut users)[0].cpu, 0);
}

#[test]
fn a_uid_with_no_name_shows_its_number() {
    let mut p = proc_at(1, 0, (0, 0));
    // No system has a user with this number.
    p.uid = 3_999_999_999;
    let r = reading(vec![p], Instant::now());
    assert_eq!(rows(&r, &r, &mut Users::of(&[]))[0].user, "3999999999");
}

#[test]
fn signals_have_this_hosts_numbers() {
    let number = |n| SIGNALS.iter().find(|s| s.0 == n).unwrap().1;
    assert_eq!((number("TERM"), number("KILL")), (15, 9));
    let stop = if cfg!(target_os = "linux") {
        (19, 18)
    } else {
        (17, 19)
    };
    assert_eq!((number("STOP"), number("CONT")), stop);
}
