//! Translated from `std.tasks`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tasks_det_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn conc_add(x: u64, y: u64) -> u64 {
    let (a, b) = rt::sure(rt::tasks::scope(|scope_1__| {
        let arm_1_0__ = scope_1__.fork(move || {
            rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(x * 2) })
        });
        let arm_1_1__ = scope_1__.fork(move || {
            rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(y + 3) })
        });
        match (arm_1_0__.join(), arm_1_1__.join()) {
            (Ok(v0__), Ok(v1__)) => Ok((v0__, v1__)),
            (v0__, v1__) => Err(rt::tasks::first_failure([v0__.err(), v1__.err()], |_| {
                false
            })),
        }
    }));
    a + b
}

// std/tasks_det_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn may_fail_a(should: bool, val: u64) -> Result<u64, DetErrA> {
    if should {
        return Err(DetErrA { code: val });
    }
    Ok(val)
}

// std/tasks_tests.blood
#[cfg(test)]
/// A heap `str`, or the same word failed as a `WordErr`.
#[cfg(test)]
pub(crate) fn heap_word(n: u64, bad: bool) -> Result<Str, WordErr> {
    let w = rt::text(&[&"word-", &n, &"-tail"]);
    if bad {
        return Err(WordErr { text: w.clone() });
    }
    Ok(w)
}

// std/tasks_tests.blood
#[cfg(test)]
/// Natively `Tasks.Deterministic.fork` runs each job inline, so an arm's completion position is
/// its lexical one: the first arm publishes every time (the red probe saw 4 of 8 wrong).
#[cfg(test)]
pub fn native_race_order(counter: &Atomic<u64>) -> u64 {
    let mut misses = 0u64;
    rt::tasks::scope(|scope_1__| {
        for i in 0u64..8 {
            let winner = rt::sure({
                let won_3__ = rt::tasks::Winner::new();
                let won_3__ = &won_3__;
                rt::tasks::scope(|scope_3__| {
                    let arm_3_0__ = scope_3__.fork(move || {
                        won_3__.arm(0, || -> Result<_, std::convert::Infallible> {
                            Ok(counter.fetch_add(1, rt::sync::Ordering::SeqCst))
                        })
                    });
                    let arm_3_1__ = scope_3__.fork(move || {
                        won_3__.arm(1, || -> Result<_, std::convert::Infallible> {
                            Ok(counter.fetch_add(1, rt::sync::Ordering::SeqCst))
                        })
                    });
                    won_3__.pick([arm_3_0__.join(), arm_3_1__.join()])
                })
            });
            if winner != i * 2 {
                misses = misses + 1;
            }
        }
    });
    misses
}

// std/tasks_timeout_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn raise_timeout() -> Result<u64, Timeout> {
    Err(Timeout {})
}
