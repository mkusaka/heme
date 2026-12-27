//! Translated from `std.sync`.
pub use crate::made::types::*;
use crate::sync::Mutex;
use crate::*;
use std::sync::Arc;

// std/sync/atomic_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn atomic_lin_consume(p: AtomicLinProbe) -> u64 {
    let AtomicLinProbe { tag } = p;
    tag
}

// std/sync/atomic_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn atomic_lin_make(tag: u64) -> AtomicLinProbe {
    AtomicLinProbe { tag }
}

// std/sync/channel_tests.blood
#[cfg(test)]
/// `k` threads, or the pool's width when it has fewer: every job of a wave this wide runs at once.
#[cfg(test)]
pub(crate) fn channel_pool_n(k: u64) -> u64 {
    let w = rt::rt::pool_width();
    if w < k { w } else { k }
}

// std/sync/channel_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ch_stop_after(ms: u64) -> Result<u64, ChStopped> {
    rt::sync::ch_nap_ms(ms);
    Err(ChStopped {})
}

// std/sync/channel_tests.blood
#[cfg(test)]
/// Waits for an item in a scope of its own and cancels that scope after about `ns` nanoseconds.
#[cfg(test)]
pub(crate) fn ch_recv_cancelled_after(ch: &Channel<u64>, ns: u64) -> u64 {
    rt::tasks::scope(|scope_1__| {
        let tok = rt::tasks::scope_token();
        let t = scope_1__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(ch.recv().unwrap_or(0)) });
        rt::sync::ch_busy_ns(ns);
        tok.cancel();
        rt::sure(t.join())
    })
}

// std/sync/channel_tests.blood
#[cfg(test)]
/// `ch_recv_cancelled_after` for a `send`: whether the item went in.
#[cfg(test)]
pub(crate) fn ch_send_cancelled_after(ch: &Channel<u64>, item: u64, ns: u64) -> bool {
    rt::tasks::scope(|scope_1__| {
        let tok = rt::tasks::scope_token();
        let t = scope_1__
            .fork(move || -> Result<_, std::convert::Infallible> { Ok(ch.send(item).is_ok()) });
        rt::sync::ch_busy_ns(ns);
        tok.cancel();
        rt::sure(t.join())
    })
}

// std/sync/channel_tests.blood
#[cfg(test)]
/// Naps for about `ms` milliseconds (virtual time under VM fibers).
#[cfg(test)]
pub(crate) fn ch_nap_ms(ms: u64) {
    let gate = rt::WaitFlag::new();
    let _ = gate.wait_timeout(ms * 1_000_000);
}

// std/sync/channel_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ch_busy_ns(ns: u64) {
    let until: u64 = rt::rt::monotonic_ns() + ns;
    while rt::rt::monotonic_ns() < until {}
}
