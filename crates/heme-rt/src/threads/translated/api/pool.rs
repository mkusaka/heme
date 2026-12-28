//! [`crate::pool`] over the translated runtime.
use crate::threads::translated as mp;
pub use mp::over::{Parker, Waiters, block_on, carrier_limit, lock, width, yield_now};
use std::cell::Cell;

thread_local! {
    /// What the pool said when this thread gave its token away.
    static GAVE: Cell<mp::BlockToken> = const { Cell::new(mp::BlockToken { page_id: 0, slot: 0, gen_: 0 }) };
}
/// `chan_can_spin`: whether a thread may look at a channel for a while instead of sleeping.
pub fn may_spin() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    let cpus = mp::os::root(mp::ROOT_POOL_CPUS).load(Relaxed);
    if cpus == 1 {
        return false;
    }
    // SAFETY: the word holds the page of the pool, or 0. A page that was published is never given back.
    let page = unsafe { mp::Page::at(mp::os::root(mp::ROOT_POOL_PAGE).load(Relaxed)) };
    if page.is_none() {
        return cpus > 1;
    }
    if page.w64(mp::POOL_SPIN_SUPPRESS_OFF).load(Relaxed) != 0 {
        return false;
    }
    let target = page.w64(mp::POOL_TARGET_OFF).load(Relaxed);
    let eff = if target == 0 {
        page.w64(mp::POOL_WIDTH_OFF).load(Relaxed)
    } else {
        target
    };
    eff > 1 && mp::pool_p_held_relaxed(page) <= eff
}
/// Whether this thread has a token.
pub fn holds() -> bool {
    false
}
/// Gives the token away before the thread blocks. Answers whether there was one, for [`exit_blocking`].
pub fn enter_blocking() -> bool {
    let token = mp::enter_blocking(mp::BlockKind::Syscall);
    let held = mp::block_token_held(token);
    if held {
        GAVE.set(token);
    }
    held
}
/// Takes a token again after [`enter_blocking`].
pub fn exit_blocking(gave: bool) {
    if gave {
        mp::exit_blocking(GAVE.get());
    }
}
/// Runs `f`, which may block, without a token.
pub fn blocking<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            exit_blocking(self.0);
        }
    }
    let _back = Back(enter_blocking());
    f()
}

/// `std.rt.pool_block_hint`: what a wait in slices does between them.
pub(crate) fn block_hint() {
    mp::pool_block_hint();
}
// A wait for descriptors in a scope is woken by the end of the scope.
pub(crate) use mp::{
    cancel_poll_arm, cancel_poll_node, cancel_poll_trackable, cancel_wait_unregister,
};
