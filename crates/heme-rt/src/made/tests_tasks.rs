//! Translated from `std.tests.tasks`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/tasks_tests.blood
#[test]
#[cfg(test)]
fn joining_and_cancelling_finished_tasks_drop_their_heap_owning_result_str_worderr_once() {
    rt::testing::check(|| {
        let _layer_2 = rt::tasks::deterministic();

        let total = rt::tasks::scope_with(2, |scope_1__| {
            let a = scope_1__
                .fork(move || -> Result<_, WordErr> { Ok(rt::tasks::heap_word(1, false)?) });
            let b = scope_1__
                .fork(move || -> Result<_, WordErr> { Ok(rt::tasks::heap_word(2, true)?) });
            let c = scope_1__
                .fork(move || -> Result<_, WordErr> { Ok(rt::tasks::heap_word(3, false)?) });
            let d = scope_1__
                .fork(move || -> Result<_, WordErr> { Ok(rt::tasks::heap_word(4, true)?) });
            c.cancel();
            d.cancel();
            let ra: Result<Str, WordErr> = a.join();
            let rb: Result<Str, WordErr> = b.join();
            let la = match ra {
                Ok(value) => value == "word-1-tail",
                Err(..) => false,
            };
            let lb = match rb {
                Ok(..) => false,
                Err(error) => error.text == "word-2-tail",
            };
            la && lb
        });
        assert!(total);
        Ok(())
    });
}

// std/tasks_tests.blood
#[test]
#[cfg(test)]
fn a_race_picks_the_arm_that_published_first_natively_eight_inline_fork_races_pick_the_left_arm() {
    rt::testing::check(|| {
        let _layer_1 = rt::tasks::deterministic();

        let counter = rt::Atomic::new(0);
        let misses = rt::tasks::native_race_order(&counter);
        let visits = rt::Atomic::into_inner(counter);
        assert_eq!(visits, 16);
        assert_eq!(misses, 0);
        Ok(())
    });
}
