use crate::threads::translated::api::tasks::*;
use crate::threads::translated::over::off_pool;
use std::sync::atomic::{AtomicU64, Ordering};
#[test]
fn waves() {
    let items: Vec<u64> = (0..64).collect();
    for _ in 0..200 {
        let out = par_map(&items, |x| x * x);
        assert!(out.iter().enumerate().all(|(i, v)| *v == (i * i) as u64) && out.len() == 64);
    }
}
#[test]
fn many_forks_and_nested_scopes() {
    let n = AtomicU64::new(0);
    for _ in 0..20 {
        scope(|s| {
            for _ in 0..3_000 {
                s.fork(|| n.fetch_add(1, Ordering::Relaxed));
            }
            s.fork(|| {
                scope(|t| {
                    for _ in 0..50 {
                        t.fork(|| {
                            scope(|u| {
                                u.fork(|| n.fetch_add(1, Ordering::Relaxed));
                            })
                        });
                    }
                })
            });
        });
    }
    assert_eq!(n.load(Ordering::Relaxed), 20 * 3_050);
}
#[test]
fn threads_outside_of_the_pool() {
    let n = AtomicU64::new(0);
    std::thread::scope(|t| {
        for _ in 0..6 {
            t.spawn(|| {
                for _ in 0..200 {
                    scope(|s| {
                        for _ in 0..20 {
                            s.fork(|| n.fetch_add(1, Ordering::Relaxed));
                        }
                    })
                }
            });
        }
    });
    assert_eq!(n.load(Ordering::Relaxed), 24_000);
}
#[test]
fn blocking_jobs() {
    let n = AtomicU64::new(0);
    for _ in 0..10 {
        {
            let _off = off_pool();
            scope(|s| {
                for _ in 0..40 {
                    s.fork(|| {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                        n.fetch_add(1, Ordering::Relaxed);
                    });
                }
            });
        }
    }
    assert_eq!(n.load(Ordering::Relaxed), 400);
}
/// `cgroup_plain_mount` answers for the table of mounts. Where both can be read, they have to say the same.
#[test]
fn the_limits_do_not_depend_on_how_the_mounts_are_found() {
    use crate::threads::translated::*;
    let (kind, groups) = cgroup_read_all(b"/proc/self/cgroup");
    if kind == CG_OK {
        let (kind, mounts) =
            os::cgroup_read_all_with_cap(b"/proc/self/mountinfo", CGROUP_MOUNTINFO_READ_CAP);
        let table = cgroup_limits_from(kind, &mounts, &groups, CgroupProbe::PidsAndCpu);
        assert_eq!(cgroup_limits(CgroupProbe::PidsAndCpu), table);
        eprintln!(
            "known without the table: {}",
            os::cgroup_plain_mount(&groups).is_some()
        );
    }
}
