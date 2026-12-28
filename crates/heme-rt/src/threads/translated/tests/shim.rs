//! Names of Blood that Rust has under others, for the tests only. No behaviour of the runtime is written here.
use crate::threads::translated::*;
pub(crate) use crate::threads::translated::{
    Atomic, Barrier, CachePadded, Cell, Duration, Latch, Mutex, Semaphore, Shared, WaitBudget,
    WaitFlag, latch_process_seed, next_unique_id,
};
pub use crate::*;
pub use rt::AtomicCell;
pub type Bytes = Vec<u8>;
/// What Blood counts as an allocation: those of Rust's allocator, and those of `os::alloc`.
pub fn heap_allocs() -> u64 {
    crate::perf::heap_allocs()
}
pub mod rt {
    pub(crate) use crate::threads::translated::Cell;
    pub use crate::*;
    /// `std.text.show`.
    pub fn shown_text(x: &(impl crate::Piece + Sized)) -> crate::Str {
        crate::text(&[x])
    }
    /// Only a field that keeps the structure from being copied.
    #[derive(Debug)]
    pub struct AtomicCell(#[allow(dead_code)] std::sync::atomic::AtomicU64);
    impl AtomicCell {
        pub fn new(v: u64) -> AtomicCell {
            AtomicCell(std::sync::atomic::AtomicU64::new(v))
        }
        pub fn into_addr(self) -> u64 {
            self.0.into_inner()
        }
    }
    pub mod vec_ {
        pub fn try_remove<T>(v: &mut Vec<T>, at: u64) -> Option<T> {
            (at < v.len() as u64).then(|| v.remove(at as usize))
        }
    }
    pub mod hot {
        // Blood's box has a head of 32 bytes in front of the value, at a multiple of 32.
        pub fn box_new<T>(value: T) -> u64 {
            let at = crate::threads::translated::os::alloc(32 + size_of::<T>() as u64, 32);
            crate::threads::translated::t::put(at, value);
            at
        }
        pub fn box_drop<T>(at: u64) {
            crate::threads::translated::t::free(at, 32);
        }
    }
    pub mod raw {
        pub mod sys {
            pub mod proc_sys {
                pub fn _exit(code: i32) {
                    // SAFETY: ends the process.
                    unsafe { libc::_exit(code) }
                }
            }
        }
    }
    pub mod time {
        use crate::threads::translated::Duration;
        pub fn seconds(n: i64) -> Duration {
            Duration {
                ns: n * 1_000_000_000,
            }
        }
        pub fn nanos(ns: i64) -> Duration {
            Duration { ns }
        }
    }
    pub mod testing {
        pub use crate::testing::*;
        #[track_caller]
        pub fn expect_trap_msg(want: &str, f: impl FnOnce()) {
            // The words of heme-rt for a budget of allocations that is used up.
            crate::testing::expect_trap_msg(
                if want == "heap_budget_exceeded" {
                    "allocations, at most"
                } else {
                    want
                },
                f,
            );
        }
    }
    pub mod test {
        /// `f` in a process of its own ends with `code`.
        pub fn expect_exit(code: i32, f: impl FnOnce()) {
            // SAFETY: nextest gives each test a process of its own, and the other threads of it only wait.
            let child = unsafe { libc::fork() };
            if child == 0 {
                let went_on = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_ok();
                // SAFETY: the child ends here.
                unsafe { libc::_exit(if went_on { 0 } else { 101 }) };
            }
            let mut status = 0;
            // SAFETY: `status` is writable, and the child is ours.
            assert_eq!(unsafe { libc::waitpid(child, &raw mut status, 0) }, child);
            assert!(
                libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == code,
                "{status:#x}"
            );
        }
    }
    pub mod tasks {
        pub use crate::threads::translated::api::tasks::*;
        // The functions of `std.tasks.Tasks`, for the tests that open a scope by hand.
        use crate::threads::translated::{CancelToken, ScopeFrame};
        /// `Task<(), NoError>` as `Tasks.fork` answers it: the key of its scope, and the id.
        pub struct RawTask {
            key: u64,
            id: u64,
        }
        impl RawTask {
            pub fn cancel(self) {
                cancel(crate::threads::translated::make_cancel_token(self.key, 0));
            }
        }
        pub fn scope_enter(parent: CancelToken, max: Option<u64>) -> ScopeFrame {
            crate::threads::translated::over::start_limit();
            crate::threads::translated::det_scope_enter(parent, max, 0x9e37_79b9_7f4a_7c15)
        }
        fn inline() -> bool {
            is_provided()
        }
        pub fn token(f: &ScopeFrame) -> CancelToken {
            if inline() || crate::threads::translated::over::is_off_pool() {
                return f.token();
            }
            // SAFETY: the test closes the scope before the frame goes away.
            crate::threads::translated::make_cancel_token(
                unsafe { crate::threads::translated::Word::of64(&f.cancel_cell) }.addr(),
                crate::threads::translated::scope_hub_deferred(f),
            )
        }
        pub fn fork<'a>(f: &ScopeFrame, mut job: impl FnMut() + 'a) -> RawTask {
            if inline() {
                let key = crate::threads::translated::scope_task_cancel_key(f);
                let id = f.task_seq.fetch_add(
                    1,
                    crate::threads::translated::tests::shim::rt::sync::Ordering::AcqRel,
                ) + 1;
                job();
                return RawTask { key, id };
            }
            if crate::threads::translated::over::is_off_pool() {
                let key = crate::threads::translated::scope_task_cancel_key(f);
                return RawTask {
                    key,
                    id: crate::threads::translated::tests::shim3::blocking_fork_id(f, job),
                };
            }
            let key = crate::threads::translated::pool_task_cancel_key(f);
            RawTask {
                key,
                id: crate::threads::translated::tests::shim3::pool_fork_id(f, job),
            }
        }
        pub fn join_raw(t: RawTask) {
            crate::threads::translated::task_native_join(t.id, 0);
        }
        pub fn task_forget(_: RawTask) {}
        pub fn scope_exit(f: &ScopeFrame) {
            if inline() {
                crate::threads::translated::det_scope_exit(f);
            } else if crate::threads::translated::over::is_off_pool() {
                crate::threads::translated::blocking_scope_exit(f);
            } else {
                crate::threads::translated::pool_scope_exit(f);
            }
        }
        pub fn scope_context(next: Option<CancelToken>) -> CancelToken {
            crate::threads::translated::exchange_scope(next)
        }
        pub fn cancel(tok: CancelToken) {
            crate::threads::translated::native_cancel(tok);
        }
        pub fn is_cancelled(tok: CancelToken) -> bool {
            crate::threads::translated::det_is_cancelled(tok)
        }
        // As in std/tasks.blood: fibers belong to the machine that Blood runs its tests on. In a native program a fiber is a call.
        pub fn fiber_spawn(job: impl FnOnce()) -> u64 {
            job();
            0
        }
        pub fn for_n_unordered(n: u64, width: u64, f: impl Fn(u64) + Sync) {
            scope_with(width, |s| {
                for i in 0..n {
                    let f = &f;
                    s.fork(move || -> Result<(), std::convert::Infallible> {
                        f(i);
                        Ok(())
                    });
                }
            });
        }
        pub fn fiber_join(_id: u64) {}
        pub fn fiber_seed(_seed: u64) {}
        pub fn fiber_yield() {}
        pub fn fiber_sleep(_ns: u64) {}
        pub fn fiber_now() -> u64 {
            0
        }
    }
    pub fn zeroed_atomic_u32(n: u64) -> Vec<crate::threads::translated::Atomic<u32>> {
        (0..n)
            .map(|_| crate::threads::translated::Atomic::<u32>::new(0))
            .collect()
    }
    pub fn zeroed_atomic_u64(n: u64) -> Vec<crate::threads::translated::Atomic<u64>> {
        (0..n)
            .map(|_| crate::threads::translated::Atomic::<u64>::new(0))
            .collect()
    }
}
