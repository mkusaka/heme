//! Translated from `std.tests.sync_barrier`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/barrier_tests.blood
#[test]
#[cfg(test)]
fn barrier_oversubscribed_2_n_concurrent_callers_form_two_clean_generations() {
    rt::testing::check(|| {
        let b = rt::Barrier::new(2);
        let leaders = rt::Atomic::new(0);
        let finished = rt::Atomic::new(0);
        rt::tasks::scope(|scope_1__| {
            let a = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let c = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let d = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let e = {
                let b = &b;
                let finished = &finished;
                let leaders = &leaders;
                scope_1__.fork(move || -> Result<_, std::convert::Infallible> {
                    if b.wait() {
                        let _ = leaders.fetch_add(1, rt::sync::Ordering::AcqRel);
                    }
                    let _ = finished.fetch_add(1, rt::sync::Ordering::AcqRel);
                    Ok(())
                })
            };
            let _ = a.join();
            let _ = c.join();
            let _ = d.join();
            let _ = e.join();
        });
        assert_eq!(finished.load(rt::sync::Ordering::Acquire), 4);
        assert_eq!(leaders.load(rt::sync::Ordering::Acquire), 2);
        Ok(())
    });
}
