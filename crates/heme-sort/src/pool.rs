//! Worker threads that share the slots of one parallel step, as `par_for_chunks_mut` of
//! Blood's `std.tasks` does.
//!
//! Workers and the caller take the next slot from a counter, so a thread that the system does
//! not run holds up nothing that it has not begun. A thread that finds no work sleeps at once.
//! `rayon` yields the processor dozens of times first, and on a busy machine each time puts
//! the thread behind every other process.
use crate::sys;
use std::any::Any;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// One parallel step.
struct Step {
    /// Runs one slot. Dangles once `finished` is `slots`.
    run: *const (dyn Fn(usize) + Sync),
    slots: usize,
    next: AtomicUsize,
    finished: Mutex<Finished>,
    all: Condvar,
}

#[derive(Default)]
struct Finished {
    slots: usize,
    panic: Option<Box<dyn Any + Send>>,
}

// SAFETY: `run` points to a `Sync` closure, and `work` only uses it while its owner waits.
unsafe impl Send for Step {}
// SAFETY: as above. The other fields are `Sync`.
unsafe impl Sync for Step {}

/// No code that holds a lock here can panic.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Step {
    /// Runs slots until none is left to begin.
    fn work(&self) {
        loop {
            let i = self.next.fetch_add(1, Ordering::Relaxed);
            if i >= self.slots {
                return;
            }
            // SAFETY: slot `i` is not finished, so `for_each` still waits and keeps the closure.
            let run = unsafe { &*self.run };
            let result = catch_unwind(AssertUnwindSafe(|| run(i)));
            let mut done = lock(&self.finished);
            done.slots += 1;
            if let Err(panic) = result {
                done.panic = Some(panic);
            }
            if done.slots == self.slots {
                self.all.notify_one();
            }
        }
    }
}

/// The steps that may have slots to begin.
pub struct Pool {
    steps: Mutex<VecDeque<Arc<Step>>>,
    wake: Condvar,
}

impl Pool {
    pub const fn new() -> Pool {
        Pool {
            steps: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
        }
    }

    /// Starts `n` workers, or as many as the system allows. The caller of `for_each` takes
    /// part, so that none at all is enough.
    pub fn start(&'static self, n: usize) {
        for _ in 0..n {
            let worker = std::thread::Builder::new().name("hsort".into());
            if worker.spawn(|| self.serve()).is_err() {
                return;
            }
        }
    }

    fn serve(&self) {
        sys::prefer_fast_cores();
        let mut steps = lock(&self.steps);
        loop {
            let Some(step) = steps.front().map(Arc::clone) else {
                steps = (self.wake.wait(steps)).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            drop(steps);
            step.work();
            steps = lock(&self.steps);
            steps.retain(|s| !Arc::ptr_eq(s, &step));
        }
    }

    /// Calls `run` for each number below `slots`, and returns when every call has.
    pub fn for_each(&self, slots: usize, run: &(dyn Fn(usize) + Sync)) {
        // SAFETY: this only extends the lifetime. The step uses `run` for a slot before that
        // slot is finished, and this function returns after all of them are.
        let run = unsafe {
            std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const (dyn Fn(usize) + Sync)>(run)
        };
        let step = Arc::new(Step {
            run,
            slots,
            next: AtomicUsize::new(0),
            finished: Mutex::default(),
            all: Condvar::new(),
        });
        lock(&self.steps).push_back(Arc::clone(&step));
        for _ in 1..slots {
            self.wake.notify_one();
        }
        step.work();
        let mut done = lock(&step.finished);
        while done.slots < slots {
            done = (step.all.wait(done)).unwrap_or_else(PoisonError::into_inner);
        }
        let panic = done.panic.take();
        drop(done);
        lock(&self.steps).retain(|s| !Arc::ptr_eq(s, &step));
        if let Some(panic) = panic {
            resume_unwind(panic);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn pool(workers: usize) -> &'static Pool {
        let pool: &'static Pool = Box::leak(Box::new(Pool::new()));
        pool.start(workers);
        pool
    }

    #[test]
    fn every_slot_runs_once() {
        for workers in [0, 1, 7] {
            let pool = pool(workers);
            for slots in [0, 1, 2, 8, 100] {
                let runs: Vec<_> = (0..slots).map(|_| AtomicUsize::new(0)).collect();
                pool.for_each(slots, &|i| _ = runs[i].fetch_add(1, Ordering::Relaxed));
                assert!(runs.iter().all(|n| n.load(Ordering::Relaxed) == 1));
                assert!(lock(&pool.steps).is_empty());
            }
        }
    }

    #[test]
    fn steps_of_several_threads_and_steps_within_steps_end() {
        let pool = pool(3);
        let sum = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..6 {
                s.spawn(|| {
                    pool.for_each(5, &|_| {
                        pool.for_each(4, &|i| _ = sum.fetch_add(i, Ordering::Relaxed));
                    });
                });
            }
        });
        assert_eq!(sum.into_inner(), 6 * 5 * 6);
    }

    #[test]
    fn the_caller_waits_for_slots_of_other_threads() {
        let pool = pool(1);
        let caller = std::thread::current().id();
        let (both, ended) = (std::sync::Barrier::new(2), AtomicUsize::new(0));
        pool.for_each(2, &|_| {
            both.wait();
            if std::thread::current().id() != caller {
                std::thread::sleep(Duration::from_millis(50));
            }
            ended.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(ended.into_inner(), 2);
    }

    /// Else the caller could free what the other slots still use.
    #[test]
    fn a_panic_is_passed_on_after_the_other_slots_end() {
        let pool = pool(3);
        let ended = AtomicUsize::new(0);
        let step = || {
            pool.for_each(8, &|i| {
                assert!(i != 2, "slot two");
                std::thread::sleep(Duration::from_millis(5));
                ended.fetch_add(1, Ordering::Relaxed);
            });
        };
        assert!(catch_unwind(AssertUnwindSafe(step)).is_err());
        assert_eq!(ended.load(Ordering::Relaxed), 7);
        pool.for_each(8, &|_| _ = ended.fetch_add(1, Ordering::Relaxed));
        assert_eq!(ended.into_inner(), 15);
    }
}
