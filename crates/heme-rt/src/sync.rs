//! Blood's `std.sync`, as far as the tools use it: `Mutex`, `Channel`, `WaitFlag` and `Barrier`.
//!
//! `Shared<T>` is `Arc<T>`, and `Atomic<T>` one of Rust's atomic types. A thread that sleeps in one
//! of these gives its token to another carrier ([`crate::pool`]). A wait in a channel or a flag also
//! ends when the scope of the thread is cancelled.
use crate::pool::{self, Waiters, lock};
use crate::tasks::{self, scope_cancelled};
use std::cell::UnsafeCell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize};
pub use std::sync::atomic::{Ordering, fence};
use std::time::Instant;

/// What the test files of `std.sync` declare.
#[cfg(test)]
pub(crate) use crate::made::sync::*;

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

    pub fn is_locked(&self) -> bool {
        self.state.load(Ordering::Acquire) != FREE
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

    pub fn try_lock(&self) -> Option<Guard<'_, T>> {
        match self.swap(FREE, LOCKED) {
            Ok(_) => Some(self.held()),
            Err(POISONED) => panic!("a panic left this lock"),
            Err(_) => None,
        }
    }

    /// `Mutex.with`.
    #[inline]
    pub fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.lock())
    }

    /// `Mutex.try_with`: `None` when another thread holds the lock.
    pub fn try_with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        self.try_lock().map(|mut g| f(&mut g))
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

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SendError<T> {
    Full(T),
    Closed(T),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum TryRecvError {
    Empty,
    Closed,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum RecvTimeoutError {
    Timeout,
    Closed,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct ChannelClosed;

/// `CHAN_SPIN_ITERS`: how often the one thread that may looks before it sleeps.
const LOOKS: u32 = 4_096;

struct Queue<T> {
    items: VecDeque<T>,
    closed: bool,
    sinks: usize,
    receivers: usize,
}

struct Cell<T> {
    /// 0 for no limit.
    cap: usize,
    queue: Mutex<Queue<T>>,
    /// Changes with every item and with the end, for looks without the lock.
    changes: AtomicU32,
    /// Whether a thread looks. A second one sleeps at once.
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
    fn try_send(&self, item: T) -> Result<(), SendError<T>> {
        let mut q = self.queue.lock();
        if q.closed {
            return Err(SendError::Closed(item));
        }
        if self.cap > 0 && q.items.len() >= self.cap {
            return Err(SendError::Full(item));
        }
        q.items.push_back(item);
        drop(q);
        self.changes.fetch_add(1, Ordering::SeqCst);
        self.not_empty.wake_one();
        Ok(())
    }

    fn send(&self, mut item: T) -> Result<(), SendError<T>> {
        loop {
            match self.try_send(item) {
                Err(SendError::Full(back)) => item = back,
                done => return done,
            }
            if scope_cancelled() {
                return Err(SendError::Closed(item));
            }
            let room = || {
                let q = self.queue.lock();
                q.closed || q.items.len() < self.cap
            };
            tasks::sleep_on(&self.not_full, None, room);
        }
    }

    fn try_recv(&self) -> Result<T, TryRecvError> {
        let mut q = self.queue.lock();
        match q.items.pop_front() {
            Some(item) => {
                drop(q);
                if self.cap > 0 {
                    self.not_full.wake_one();
                }
                Ok(item)
            }
            None if q.closed => Err(TryRecvError::Closed),
            None => Err(TryRecvError::Empty),
        }
    }

    /// Looks for a change without the lock, if no other thread does. Returns whether it saw one.
    fn look(&self, before: u32) -> bool {
        if !pool::may_spin() || self.looking.swap(true, Ordering::Acquire) {
            return false;
        }
        let seen = (0..LOOKS).any(|_| self.changes.load(Ordering::Acquire) != before);
        self.looking.store(false, Ordering::Release);
        seen
    }

    fn recv_until(&self, end: Option<Instant>) -> Result<T, RecvTimeoutError> {
        loop {
            let before = self.changes.load(Ordering::SeqCst);
            match self.try_recv() {
                Ok(item) => return Ok(item),
                Err(TryRecvError::Closed) => return Err(RecvTimeoutError::Closed),
                Err(TryRecvError::Empty) => {}
            }
            if self.look(before) {
                continue;
            }
            if scope_cancelled() {
                return Err(RecvTimeoutError::Closed);
            }
            if end.is_some_and(|e| Instant::now() >= e) {
                return Err(RecvTimeoutError::Timeout);
            }
            let item = || {
                let q = self.queue.lock();
                q.closed || !q.items.is_empty()
            };
            tasks::sleep_on(&self.not_empty, end, item);
        }
    }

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
            pub fn try_recv(&self) -> Result<T, TryRecvError> {
                self.0.try_recv()
            }
            /// Waits for an item. Fails once the channel is empty and closed, or empty while the
            /// scope of this thread is cancelled.
            pub fn recv(&self) -> Result<T, ChannelClosed> {
                self.0.recv_until(None).map_err(|_| ChannelClosed)
            }
            pub fn recv_timeout(&self, timeout_ns: u64) -> Result<T, RecvTimeoutError> {
                self.0.recv_until(Some(tasks::deadline(timeout_ns)))
            }
            pub fn len(&self) -> u64 {
                self.0.queue.lock().items.len() as u64
            }
            pub fn is_empty(&self) -> bool {
                self.len() == 0
            }
            pub fn is_closed(&self) -> bool {
                self.0.queue.lock().closed
            }
        }
    )*};
}
receive!(Channel, Receiver);

macro_rules! send {
    ($($name:ident),*) => {$(
        impl<T> $name<T> {
            pub fn try_send(&self, item: T) -> Result<(), SendError<T>> {
                self.0.try_send(item)
            }
            /// Waits for room. Gives the item back once the channel is closed, or full while the
            /// scope of this thread is cancelled.
            pub fn send(&self, item: T) -> Result<(), SendError<T>> {
                self.0.send(item)
            }
            /// Items in the queue stay for the receivers.
            pub fn close(&self) {
                self.0.close();
            }
        }
    )*};
}
send!(Channel, Sink);

impl<T> Channel<T> {
    /// A channel for `cap` items, or for any number with 0.
    pub fn new(cap: u64) -> Channel<T> {
        Channel(Arc::new(Cell {
            cap: usize::try_from(cap).unwrap_or(usize::MAX),
            queue: Mutex::new(Queue {
                items: VecDeque::new(),
                closed: false,
                sinks: 0,
                receivers: 0,
            }),
            changes: AtomicU32::new(0),
            looking: AtomicBool::new(false),
            not_empty: Waiters::new(),
            not_full: Waiters::new(),
        }))
    }

    pub fn unbounded() -> Channel<T> {
        Channel::new(0)
    }

    pub fn sink(&self) -> Sink<T> {
        new_sink(&self.0)
    }

    /// `Channel.with_receiver`.
    pub fn with_receiver<R>(&self, f: impl FnOnce(&Receiver<T>) -> R) -> R {
        f(&new_receiver(&self.0))
    }

    /// Moves every item to the end of `out`, and returns how many there were.
    pub fn drain(&self, out: &mut Vec<T>) -> u64 {
        self.0.drain(out)
    }

    /// Closes the channel and returns what was in it.
    pub fn into_vec(self) -> Vec<T> {
        let mut out = Vec::new();
        self.0.close();
        self.0.drain(&mut out);
        out
    }

    /// `Channel.close_drain`.
    pub fn close_drain(self, drop_item: impl FnMut(T)) {
        self.into_vec().into_iter().for_each(drop_item);
    }

    pub fn release(self) {}
}

/// Blood's channel has to be released. Here that happens on its own.
impl<T> Drop for Channel<T> {
    fn drop(&mut self) {
        self.0.close();
        self.0.drain(&mut Vec::new());
    }
}

fn new_sink<T>(cell: &Arc<Cell<T>>) -> Sink<T> {
    let mut q = cell.queue.lock();
    if !q.closed {
        q.sinks += 1;
    }
    Sink(Arc::clone(cell))
}

fn new_receiver<T>(cell: &Arc<Cell<T>>) -> Receiver<T> {
    let mut q = cell.queue.lock();
    if !q.closed {
        q.receivers += 1;
    }
    Receiver(Arc::clone(cell))
}

impl<T> Sink<T> {
    pub fn share(&self) -> Sink<T> {
        new_sink(&self.0)
    }
    pub fn release(self) {}
}

impl<T> Receiver<T> {
    pub fn share(&self) -> Receiver<T> {
        new_receiver(&self.0)
    }
    pub fn release(self) {}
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
#[derive(Debug, Default)]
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

    pub fn notify_all(&self) {
        self.set.store(true, Ordering::SeqCst);
        self.waiters.wake_all();
    }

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

    /// Waits until the flag is set, the time is over or the scope of this thread is cancelled.
    pub fn wait_cancel(&self, timeout_ns: Option<u64>) -> bool {
        let end = timeout_ns.map(tasks::deadline);
        while !self.is_set() {
            if scope_cancelled() || end.is_some_and(|e| Instant::now() >= e) {
                return self.is_set();
            }
            tasks::sleep_on(&self.waiters, end, || self.is_set());
        }
        true
    }
}

/// `Barrier`: lets threads go on once `parties` of them have come, again and again.
pub struct Barrier {
    parties: u64,
    /// How many have come in this round, and the number of the round.
    state: std::sync::Mutex<(u64, u64)>,
    waiters: Waiters,
}

impl Barrier {
    pub fn new(parties: u64) -> Barrier {
        assert!(parties > 0, "a barrier has parties");
        Barrier {
            parties,
            state: std::sync::Mutex::new((0, 0)),
            waiters: Waiters::new(),
        }
    }

    pub fn parties(&self) -> u64 {
        self.parties
    }

    /// Returns `true` for the one that came last.
    pub fn wait(&self) -> bool {
        let round = {
            let mut s = lock(&self.state);
            s.0 += 1;
            if s.0 == self.parties {
                *s = (0, s.1 + 1);
                drop(s);
                self.waiters.wake_all();
                return true;
            }
            s.1
        };
        let over = || lock(&self.state).1 != round;
        while !over() {
            pool::block_on(&self.waiters, None, over);
        }
        false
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
#[repr(transparent)]
pub struct Atomic<T: Prim>(T::Cell);
impl<T: Prim> std::fmt::Debug for Atomic<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Atomic")
    }
}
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
    #[inline]
    pub fn swap(&self, v: T, o: Ordering) -> T {
        T::swap(&self.0, v, o)
    }
    /// The value found, and whether the new one took its place.
    #[inline]
    pub fn compare_exchange(&self, old: T, new: T, ok: Ordering, no: Ordering) -> (T, bool) {
        match T::exchange(&self.0, old, new, ok, no) {
            Ok(v) => (v, true),
            Err(v) => (v, false),
        }
    }
}
impl<T: PrimInt> Atomic<T> {
    #[inline]
    pub fn fetch_add(&self, v: T, o: Ordering) -> T {
        T::add(&self.0, v, o)
    }
    #[inline]
    pub fn fetch_sub(&self, v: T, o: Ordering) -> T {
        T::sub(&self.0, v, o)
    }
    #[inline]
    pub fn fetch_and(&self, v: T, o: Ordering) -> T {
        T::and(&self.0, v, o)
    }
    #[inline]
    pub fn fetch_or(&self, v: T, o: Ordering) -> T {
        T::or(&self.0, v, o)
    }
}

/// The functions of `std.sync.Shared<T>`, which is an `Arc<T>` here.
pub struct Shared;
impl Shared {
    #[allow(clippy::new_ret_no_self, reason = "named as in Blood")]
    pub fn new<T>(value: T) -> std::sync::Arc<T> {
        std::sync::Arc::new(value)
    }
    pub fn with<T, R>(s: &std::sync::Arc<T>, f: impl FnOnce(&T) -> R) -> R {
        f(s)
    }
    /// Gives the value to `drop_value` when this was the last share.
    pub fn release_with<T>(s: std::sync::Arc<T>, drop_value: impl FnOnce(T)) {
        if let Some(value) = std::sync::Arc::into_inner(s) {
            drop_value(value);
        }
    }
    pub fn release_mutex<T>(s: std::sync::Arc<Mutex<T>>) {
        drop(s);
    }
}
/// `Shared.with`: what `f` answers about the value that `shared` holds.
pub fn with<T: ?Sized, R>(shared: &std::sync::Arc<T>, f: impl FnOnce(&T) -> R) -> R {
    f(shared)
}
