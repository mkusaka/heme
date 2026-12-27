//! Translated from `std.tests.tasks_det`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tasks_det_tests.blood
#[test]
#[cfg(test)]
fn all_returns_mixed_type_tuple_and_forwards_needs_tasks_helpers() {
    rt::testing::check(|| {
        let _layer_2 = rt::tasks::deterministic();

        let (n, s, ok) = rt::sure(rt::tasks::scope(|scope_1__| {
            let arm_1_0__ = scope_1__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> {
                    Ok(rt::tasks::conc_add(10, 4))
                })
            });
            let arm_1_1__ = scope_1__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok("hello") })
            });
            let arm_1_2__ = scope_1__.fork(move || {
                rt::tasks::all_arm(|| -> Result<_, std::convert::Infallible> { Ok(true) })
            });
            match (arm_1_0__.join(), arm_1_1__.join(), arm_1_2__.join()) {
                (Ok(v0__), Ok(v1__), Ok(v2__)) => Ok((v0__, v1__, v2__)),
                (v0__, v1__, v2__) => Err(rt::tasks::first_failure(
                    [v0__.err(), v1__.err(), v2__.err()],
                    |_| false,
                )),
            }
        }));
        assert!(n == 27 && s == "hello" && ok);
        Ok(())
    });
}

// std/tasks_det_tests.blood
#[test]
#[cfg(test)]
fn race_propagates_an_error_when_both_arms_fail_and_permits_a_local_fallback() {
    rt::testing::check(|| {
        let _layer_4 = rt::tasks::deterministic();

        let err_seen = match 'try_1: {
            let _ = match {
                let won_2__ = rt::tasks::Winner::new();
                let won_2__ = &won_2__;
                rt::tasks::scope(|scope_2__| {
                    let arm_2_0__ = scope_2__.fork(move || {
                        won_2__.arm(0, || -> Result<_, DetErrA> {
                            Ok(rt::tasks::may_fail_a(true, 55)?)
                        })
                    });
                    let arm_2_1__ = scope_2__.fork(move || {
                        won_2__.arm(1, || -> Result<_, DetErrA> {
                            Ok(rt::tasks::may_fail_a(true, 66)?)
                        })
                    });
                    won_2__.pick([arm_2_0__.join(), arm_2_1__.join()])
                })
            } {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0u64)
        } {
            Ok(v) => v,
            Err(DetErrA { code }) => code,
        };
        assert!((err_seen == 55 || err_seen == 66));
        let recovered: u64 = rt::sure({
            let won_3__ = rt::tasks::Winner::new();
            let won_3__ = &won_3__;
            rt::tasks::scope(|scope_3__| {
                let arm_3_0__ = scope_3__.fork(move || {
                    won_3__.arm(0, || -> Result<_, std::convert::Infallible> {
                        Ok(match rt::tasks::may_fail_a(true, 1) {
                            Ok(v) => v,
                            Err(DetErrA { .. }) => 99,
                        })
                    })
                });
                let arm_3_1__ = scope_3__.fork(move || {
                    won_3__.arm(1, || -> Result<_, std::convert::Infallible> { Ok(88) })
                });
                won_3__.pick([arm_3_0__.join(), arm_3_1__.join()])
            })
        });
        assert!((recovered == 99 || recovered == 88));
        Ok(())
    });
}

// std/tasks_det_tests.blood
#[test]
#[cfg(test)]
fn contextual_keywords_scope_all_race_fork_remain_valid_identifiers() {
    rt::testing::check(|| {
        let scope: u64 = 1;
        let all: u64 = 2;
        let race: u64 = 3;
        let fork: u64 = 4;
        if all > 0 {
            assert_eq!(scope + all + race + fork, 10);
            Ok(())
        } else {
            assert!(false);
            Ok(())
        }
    });
}
