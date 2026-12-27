//! Translated from `std.tests.sync_atomic`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/atomic_tests.blood
#[test]
#[cfg(test)]
fn vec_atomic_u64_from_with_capacity_push_is_shared_across_forks_then_drops_at_scope_exit_with_no_drain_with()
 {
    rt::testing::check(|| {
        let n = 4096u64;
        let mut slots: Vec<Atomic<u64>> = Vec::with_capacity(n as usize);
        for i in 0..n {
            slots.push(rt::Atomic::new(i));
        }
        assert_eq!(slots.len() as u64, n);
        let cells = &slots[..];
        rt::tasks::scope(|scope_2__| {
            let a = scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                for i in 0..n {
                    let _ = cells[i as usize].fetch_add(1, rt::sync::Ordering::Relaxed);
                }
                Ok(())
            });
            let b = scope_2__.fork(move || -> Result<_, std::convert::Infallible> {
                for i in 0..n {
                    let _ = cells[i as usize].fetch_add(1, rt::sync::Ordering::Relaxed);
                }
                Ok(())
            });
            let _ = a.join();
            let _ = b.join();
        });
        let sum: u64 = {
            let (mut i, mut acc): (u64, u64) = (0, 0);
            loop {
                if i == n {
                    break acc;
                }
                {
                    (i, acc) = (
                        i + 1,
                        acc + cells[i as usize].load(rt::sync::Ordering::Acquire),
                    );
                    continue;
                };
            }
        };
        assert_eq!(sum, n * (n - 1) / 2 + 2 * n);
        // A lone cell, too, is dropped unconsumed: `Atomic<T>` is affine.
        // A lone cell, too, is dropped unconsumed: `Atomic<T>` is affine.
        let lone = rt::Atomic::new(7);
        assert_eq!(lone.load(rt::sync::Ordering::Relaxed), 7);
        Ok(())
    });
}

// std/sync/atomic_tests.blood
#[test]
#[cfg(test)]
fn vec_with_capacity_supports_atomic_u32_atomic_u64_and_linear_structs_directly() {
    rt::testing::check(|| {
        let mut w32: Vec<Atomic<u32>> = Vec::with_capacity(16);
        let a32: u64 = heap_allocs();
        for i in 0..16u64 {
            w32.push(rt::Atomic::new(i as u32));
        }
        assert!(heap_allocs() == a32 && w32.len() == 16);
        {
            let ws32 = &w32[..];
            assert_eq!(ws32[15].load(rt::sync::Ordering::Relaxed), 15);
        }
        let mut w64: Vec<Atomic<u64>> = Vec::with_capacity(16);
        let a64: u64 = heap_allocs();
        for i in 0..16u64 {
            w64.push(rt::Atomic::new(i * 3));
        }
        assert!(heap_allocs() == a64 && w64.len() == 16);
        {
            let ws64 = &w64[..];
            assert_eq!(ws64[15].load(rt::sync::Ordering::Relaxed), 45);
        }
        let mut wl: Vec<AtomicLinProbe> = Vec::with_capacity(4);
        let al: u64 = heap_allocs();
        for i in 0..4u64 {
            wl.push(rt::sync::atomic_lin_make(i + 1));
        }
        assert!(heap_allocs() == al && wl.len() == 4);
        let mut sum: u64 = 0;
        wl.into_iter().for_each(|p: AtomicLinProbe| {
            sum = sum + rt::sync::atomic_lin_consume(p);
        });
        assert_eq!(sum, 10);
        Ok(())
    });
}
