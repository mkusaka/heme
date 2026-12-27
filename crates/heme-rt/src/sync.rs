//! Blood's `std.sync`, as far as the tools use it: `Mutex`, `Channel`, `WaitFlag` and `Barrier`.
//!
//! `Shared<T>` is `Arc<T>`, and `Atomic<T>` one of Rust's atomic types. A thread that sleeps in one
//! of these gives its token to another carrier ([`crate::pool`]). A wait in a channel or a flag also
//! ends when the scope of the thread is cancelled.
use crate::pool::{self, Waiters};
use crate::tasks::{self};
use std::cell::UnsafeCell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
pub use std::sync::atomic::{Ordering, fence};
use std::time::Instant;

/// `next_unique_id`: another number for every call in this process.
pub fn next_unique_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// A number for this thread, never 0.
fn thread_id() -> usize {
    thread_local!(static ID: u8 = const { 0 });
    ID.with(|id| std::ptr::from_ref(id) as usize)
}

const FREE: u32 = 0;
const LOCKED: u32 = 1;
/// Locked, and somebody may sleep.
const CONTENDED: u32 = 2;
/// Left by a panic inside.
const POISONED: u32 = 3;

/// `Mutex<T>`. Stops the program when a thread locks it twice, or after a panic inside.
pub struct Mutex<T> {
    state: AtomicU32,
    owner: AtomicUsize,
    waiters: Waiters,
    value: UnsafeCell<T>,
}

// SAFETY: one thread at a time reaches the value, through a `Guard`.
unsafe impl<T: Send> Send for Mutex<T> {}
// SAFETY: as above.
unsafe impl<T: Send> Sync for Mutex<T> {}

impl<T> std::fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mutex(..)")
    }
}

impl<T: Default> Default for Mutex<T> {
    fn default() -> Self {
        Mutex::new(T::default())
    }
}

/// Holds the lock until it is dropped. As with the guard of Rust's own `Mutex`, only the thread that took the lock gives it back, and two
/// threads look at the value through one guard only if the value allows that.
///
/// ```
/// use heme_rt::sync::Mutex;
/// let m = Mutex::new(std::sync::atomic::AtomicU64::new(0));
/// let guard = m.lock();
/// std::thread::scope(|s| {
///     s.spawn(|| guard.store(1, std::sync::atomic::Ordering::Relaxed));
/// });
/// ```
///
/// ```compile_fail,E0277
/// use heme_rt::sync::Mutex;
/// let m = Mutex::new(std::cell::Cell::new(0));
/// let guard = m.lock();
/// std::thread::scope(|s| {
///     s.spawn(|| guard.set(1));
/// });
/// ```
///
/// ```compile_fail,E0277
/// use heme_rt::sync::Mutex;
/// let m = Mutex::new(0);
/// let guard = m.lock();
/// std::thread::scope(|s| {
///     s.spawn(move || drop(guard));
/// });
/// ```
pub struct Guard<'a, T>(&'a Mutex<T>, PhantomData<*const ()>);

// SAFETY: a shared guard only lends `&T`, which other threads may have when `T` is `Sync`.
unsafe impl<T: Sync> Sync for Guard<'_, T> {}

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Mutex<T> {
        Mutex {
            state: AtomicU32::new(FREE),
            owner: AtomicUsize::new(0),
            waiters: Waiters::new(),
            value: UnsafeCell::new(value),
        }
    }

    pub fn into_inner(self) -> T {
        self.value.into_inner()
    }

    fn swap(&self, from: u32, to: u32) -> Result<u32, u32> {
        (self.state).compare_exchange(from, to, Ordering::Acquire, Ordering::Relaxed)
    }

    fn held(&self) -> Guard<'_, T> {
        self.owner.store(thread_id(), Ordering::Relaxed);
        Guard(self, PhantomData)
    }

    #[inline]
    pub fn lock(&self) -> Guard<'_, T> {
        if let Err(now) = self.swap(FREE, LOCKED) {
            self.lock_slow(now);
        }
        self.held()
    }

    #[cold]
    fn lock_slow(&self, mut now: u32) {
        assert!(
            self.owner.load(Ordering::Relaxed) != thread_id(),
            "this thread holds the lock"
        );
        for _ in 0..40 {
            if now != LOCKED {
                break;
            }
            now = self.state.load(Ordering::Relaxed);
        }
        let mut slept = false;
        loop {
            match now {
                // Others may still sleep after this thread did.
                FREE => match self.swap(FREE, if slept { CONTENDED } else { LOCKED }) {
                    Ok(_) => return,
                    Err(other) => now = other,
                },
                POISONED => panic!("a panic left this lock"),
                _ => {
                    if now == CONTENDED || self.swap(LOCKED, CONTENDED).is_ok() {
                        slept = true;
                        let free = || self.state.load(Ordering::SeqCst) != CONTENDED;
                        pool::block_on(&self.waiters, None, free);
                    }
                    now = self.state.load(Ordering::Relaxed);
                }
            }
        }
    }

    /// `Mutex.with`.
    #[inline]
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.lock())
    }
}

impl<T> Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: this thread holds the lock.
        unsafe { &*self.0.value.get() }
    }
}

impl<T> DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: this thread holds the lock, and the guard is borrowed for this alone.
        unsafe { &mut *self.0.value.get() }
    }
}

impl<T> Drop for Guard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        self.0.owner.store(0, Ordering::Relaxed);
        if std::thread::panicking() {
            self.0.state.store(POISONED, Ordering::SeqCst);
            self.0.waiters.wake_all();
        } else if self.0.state.swap(FREE, Ordering::SeqCst) == CONTENDED {
            self.0.waiters.wake_one();
        }
    }
}

// ---- channels ------------------------------------------------------------------------------

struct Queue<T> {
    items: VecDeque<T>,
    closed: bool,
    sinks: usize,
    receivers: usize,
}

struct Cell<T> {
    /// 0 for no limit.
    #[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
    cap: usize,
    queue: Mutex<Queue<T>>,
    /// Changes with every item and with the end, for looks without the lock.
    changes: AtomicU32,
    /// Whether a thread looks. A second one sleeps at once.
    #[allow(dead_code, reason = "Blood has it, and nothing here uses it")]
    looking: AtomicBool,
    not_empty: Waiters,
    not_full: Waiters,
}

/// `Channel<T>`: a queue for several senders and receivers, oldest item first.
pub struct Channel<T>(Arc<Cell<T>>);

impl<T> std::fmt::Debug for Channel<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Channel")
    }
}

/// A sender. When the last one goes, the channel closes.
pub struct Sink<T>(Arc<Cell<T>>);

/// A receiver. When the last one goes, the channel closes.
pub struct Receiver<T>(Arc<Cell<T>>);

impl<T> Cell<T> {
    fn close(&self) {
        let was_open = !std::mem::replace(&mut self.queue.lock().closed, true);
        if was_open {
            self.changes.fetch_add(1, Ordering::SeqCst);
            self.not_empty.wake_all();
            self.not_full.wake_all();
        }
    }

    fn drain(&self, out: &mut Vec<T>) -> u64 {
        let items = std::mem::take(&mut self.queue.lock().items);
        self.not_full.wake_all();
        let n = items.len();
        out.extend(items);
        n as u64
    }
}

macro_rules! receive {
    ($($name:ident),*) => {$(
        impl<T> $name<T> {
        }
    )*};
}
receive!(Channel, Receiver);

macro_rules! send {
    ($($name:ident),*) => {$(
        impl<T> $name<T> {
            /// Items in the queue stay for the receivers.
            pub fn close(&self) {
                self.0.close();
            }
        }
    )*};
}
send!(Channel, Sink);

/// Blood's channel has to be released. Here that happens on its own.
impl<T> Drop for Channel<T> {
    fn drop(&mut self) {
        self.0.close();
        self.0.drain(&mut Vec::new());
    }
}

impl<T> Drop for Sink<T> {
    fn drop(&mut self) {
        let last = {
            let mut q = self.0.queue.lock();
            q.sinks = q.sinks.saturating_sub(1);
            q.sinks == 0
        };
        if last {
            self.0.close();
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        let last = {
            let mut q = self.0.queue.lock();
            q.receivers = q.receivers.saturating_sub(1);
            q.receivers == 0
        };
        if last {
            self.0.close();
        }
    }
}

// ---- flags and barriers --------------------------------------------------------------------

/// `WaitFlag`: set once, for any number of waiting threads.
#[derive(Default)]
pub struct WaitFlag {
    set: AtomicBool,
    waiters: Waiters,
}

impl WaitFlag {
    pub const fn new() -> WaitFlag {
        WaitFlag {
            set: AtomicBool::new(false),
            waiters: Waiters::new(),
        }
    }

    pub fn close(self) {}

    pub fn is_set(&self) -> bool {
        self.set.load(Ordering::SeqCst)
    }

    /// Waits at most `timeout_ns`, whatever happens to the scope. Returns whether the flag is set.
    pub fn wait_timeout(&self, timeout_ns: u64) -> bool {
        let end = tasks::deadline(timeout_ns);
        while !self.is_set() {
            if Instant::now() >= end {
                return false;
            }
            pool::block_on(&self.waiters, Some(end), || self.is_set());
        }
        true
    }
}

/// What an [`Atomic`] can hold.
pub trait Prim: Copy {
    type Cell;
    fn cell(self) -> Self::Cell;
    fn get(c: &Self::Cell, o: Ordering) -> Self;
    fn set(c: &Self::Cell, v: Self, o: Ordering);
    fn swap(c: &Self::Cell, v: Self, o: Ordering) -> Self;
    fn exchange(
        c: &Self::Cell,
        old: Self,
        new: Self,
        ok: Ordering,
        no: Ordering,
    ) -> Result<Self, Self>;
}
/// Those that can count.
pub trait PrimInt: Prim {
    fn add(c: &Self::Cell, v: Self, o: Ordering) -> Self;
    fn sub(c: &Self::Cell, v: Self, o: Ordering) -> Self;
    fn and(c: &Self::Cell, v: Self, o: Ordering) -> Self;
    fn or(c: &Self::Cell, v: Self, o: Ordering) -> Self;
}
macro_rules! prim {
    ($($t:ty: $c:ident)*) => { $(impl Prim for $t {
        type Cell = std::sync::atomic::$c;
        #[inline] fn cell(self) -> Self::Cell { Self::Cell::new(self) }
        #[inline] fn get(c: &Self::Cell, o: Ordering) -> Self { c.load(o) }
        #[inline] fn set(c: &Self::Cell, v: Self, o: Ordering) { c.store(v, o) }
        #[inline] fn swap(c: &Self::Cell, v: Self, o: Ordering) -> Self { c.swap(v, o) }
        #[inline] fn exchange(c: &Self::Cell, old: Self, new: Self, ok: Ordering, no: Ordering) -> Result<Self, Self> { c.compare_exchange(old, new, ok, no) }
    })* };
}
macro_rules! prim_int {
    ($($t:ty)*) => { $(impl PrimInt for $t {
        #[inline] fn add(c: &Self::Cell, v: Self, o: Ordering) -> Self { c.fetch_add(v, o) }
        #[inline] fn sub(c: &Self::Cell, v: Self, o: Ordering) -> Self { c.fetch_sub(v, o) }
        #[inline] fn and(c: &Self::Cell, v: Self, o: Ordering) -> Self { c.fetch_and(v, o) }
        #[inline] fn or(c: &Self::Cell, v: Self, o: Ordering) -> Self { c.fetch_or(v, o) }
    })* };
}
prim! { bool: AtomicBool u8: AtomicU8 u32: AtomicU32 u64: AtomicU64 i32: AtomicI32 i64: AtomicI64 }
prim_int! { u8 u32 u64 i32 i64 }

/// `std.sync.Atomic`: one of Rust's atomic types, by what it holds.
pub struct Atomic<T: Prim>(T::Cell);
impl<T: Prim> Atomic<T> {
    #[inline]
    pub fn new(v: T) -> Atomic<T> {
        Atomic(v.cell())
    }
    #[inline]
    pub fn into_inner(self) -> T {
        self.load(Ordering::Relaxed)
    }
    #[inline]
    pub fn load(&self, o: Ordering) -> T {
        T::get(&self.0, o)
    }
    #[inline]
    pub fn store(&self, v: T, o: Ordering) {
        T::set(&self.0, v, o);
    }
}
impl<T: PrimInt> Atomic<T> {}
