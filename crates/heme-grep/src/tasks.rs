//! Blood's `std.tasks`: workers that run to completion before the call returns.
use std::sync::atomic::{AtomicBool, Ordering};

/// Tells the workers of one scope to stop early.
#[derive(Clone, Copy, Debug)]
pub struct CancelToken(&'static AtomicBool);

impl CancelToken {
    pub fn cancel(self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
/// A token that nobody has cancelled. It takes one byte that is never freed; a run makes one per
/// directory it searches in order.
pub fn scope_token() -> CancelToken {
    CancelToken(Box::leak(Box::default()))
}

/// Runs `run_one(0..workers)`, each on its own thread except the last, and returns the results in
/// order.
pub fn run_workers<T: Send>(workers: usize, run_one: impl Fn(usize) -> T + Sync) -> Vec<T> {
    if workers <= 1 {
        return (0..workers).map(run_one).collect();
    }
    #[cfg(test)]
    let scope = crate::sys::TestScope::current();
    #[cfg(test)]
    let turns = turns::DETERMINISTIC.get().then(turns::Turns::default);
    #[cfg(test)]
    let run_one = |i| {
        scope.enter();
        turns::run(turns.clone(), i, || run_one(i))
    };
    let run = &run_one;
    std::thread::scope(|s| {
        let spawned: Vec<_> = (0..workers - 1).map(|i| s.spawn(move || run(i))).collect();
        let last = run(workers - 1);
        let mut out: Vec<T> = spawned
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect();
        out.push(last);
        out
    })
}
pub fn parallel_for(workers: usize, run_one: impl Fn(usize) + Sync) {
    run_workers(workers, run_one);
}

/// Blood's `Tasks.Deterministic`: one worker runs at a time, the first one first, and gives its
/// turn away only while it waits for a channel.
#[cfg(test)]
pub mod turns {
    use std::cell::{Cell, RefCell};
    use std::sync::{Arc, Condvar, Mutex};

    thread_local! {
        /// Whether the workers that this thread starts take turns.
        pub static DETERMINISTIC: Cell<bool> = const { Cell::new(false) };
        static MINE: RefCell<Option<Turns>> = const { RefCell::new(None) };
    }

    #[derive(Clone, Default)]
    pub struct Turns(Arc<(Mutex<State>, Condvar)>);
    #[derive(Default)]
    struct State {
        started: usize,
        running: bool,
    }

    impl Turns {
        fn take(&self, first: Option<usize>) {
            let (state, changed) = &*self.0;
            let blocked = |s: &mut State| s.running || first.is_some_and(|i| s.started < i);
            let mut s = changed.wait_while(state.lock().unwrap(), blocked).unwrap();
            s.running = true;
            s.started += usize::from(first.is_some());
        }
        fn give(&self) {
            self.0.0.lock().unwrap().running = false;
            self.0.1.notify_all();
        }
    }
    impl Drop for Holder {
        fn drop(&mut self) {
            if let Some(t) = MINE.take() {
                t.give();
            }
        }
    }
    struct Holder;

    pub fn run<T>(turns: Option<Turns>, i: usize, work: impl FnOnce() -> T) -> T {
        let Some(t) = turns else {
            return work();
        };
        t.take(Some(i));
        MINE.set(Some(t));
        // Gives the turn away even when the work panics.
        let _holder = Holder;
        work()
    }
    /// Lets the others run while `wait` blocks.
    pub fn while_waiting<T>(wait: impl FnOnce() -> T) -> T {
        let mine = MINE.with_borrow(Clone::clone);
        if let Some(t) = &mine {
            t.give();
        }
        let r = wait();
        if let Some(t) = &mine {
            t.take(None);
        }
        r
    }
}
