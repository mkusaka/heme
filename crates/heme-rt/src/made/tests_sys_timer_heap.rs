//! Translated from `std.tests.sys_timer_heap`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/timer_heap_tests.blood
#[test]
#[cfg(test)]
fn wait_timers_under_poll_live_survives_a_u64_max_deadline_with_a_descriptor_ready() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::poll::Live::provide();
        let _layer_3 = rt::sys::clock::Live::provide();

        let mut p: Poller = rt::sys::poll::open()?;
        let w: Waker = p.waker(rt::sys::WAKE_TOKEN)?;
        let end_1__ = 'defer_1: {
            let mut timers: TimerHeap = rt::TimerHeap::new();
            let mut out: Vec<PollEvent> = Vec::with_capacity(4);
            timers.set(0, Some(u64::MAX));
            w.wake();
            assert_eq!(
                match rt::sys::poll::wait_timers(&mut p, &mut timers, &mut out, None) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e.into()),
                },
                1
            );
            assert!(out[0].token == rt::sys::WAKE_TOKEN && timers.len() == 1);
            match rt::sys::poll::close(&mut p) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(e.into()),
            };
            Ok(())
        };
        w.release();
        end_1__
    });
}
