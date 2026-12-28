//! What is behind the addresses of `wait_line`. A [`Round`], an [`Arm`] and a [`Line`] are addresses, as in Blood: they are copied
//! freely, 0 is "none", and the links between them are kept in atomics. All that reads memory through them is here.
//!
//! What makes this sound is a promise given once, where an address is made or its memory goes away, and not at every use:
//! `at` promises that the memory is there, has the size, and stays until no copy is used; `plus` and `minus` stay inside one
//! allocation; `wait_round_free` promises that no copy is used after it. Everything behind an address is an atomic, so threads
//! that meet there never race.
use crate::threads::translated::*;

#[repr(C)]
struct RoundHead {
    ctl: Atomic<u64>,
    claim: Atomic<u32>,
    bell: Atomic<u32>,
    target: Atomic<u64>,
    deadline: Atomic<u64>,
}
#[repr(C)]
struct ArmLinks {
    prev: Link,
    next: Link,
    line: Atomic<u64>,
    meta: Atomic<u64>,
}
const _: () = {
    assert!(size_of::<RoundHead>() as u64 == WAIT_ROUND_BYTES && align_of::<RoundHead>() == 8);
    assert!(std::mem::offset_of!(RoundHead, claim) as u64 == WAIT_ROUND_CLAIM);
    assert!(std::mem::offset_of!(RoundHead, bell) as u64 == WAIT_ROUND_BELL);
    assert!(std::mem::offset_of!(RoundHead, target) as u64 == WAIT_ROUND_TARGET);
    assert!(std::mem::offset_of!(RoundHead, deadline) as u64 == WAIT_ROUND_DEADLINE);
    assert!(size_of::<ArmLinks>() as u64 == WAIT_ARM_BYTES && align_of::<ArmLinks>() == 8);
    assert!(std::mem::offset_of!(ArmLinks, prev) as u64 == WAIT_ARM_PREV);
    assert!(std::mem::offset_of!(ArmLinks, next) as u64 == WAIT_ARM_NEXT);
    assert!(std::mem::offset_of!(ArmLinks, line) as u64 == WAIT_ARM_LINE);
    assert!(std::mem::offset_of!(ArmLinks, meta) as u64 == WAIT_ARM_META);
    assert!(size_of::<Link>() as u64 == WAIT_LINE_BYTES);
};

/// A place that holds an arm or none. Only addresses of arms get in, so what comes out needs no promise.
#[repr(transparent)]
pub(crate) struct Link(Atomic<u64>);
impl Link {
    #[inline]
    pub(crate) fn load(&self, o: std::sync::atomic::Ordering) -> Arm {
        Arm(self.0.load(o))
    }
    #[inline]
    pub(crate) fn store(&self, arm: Arm, o: std::sync::atomic::Ordering) {
        self.0.store(arm.0, o);
    }
}

macro_rules! address {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(crate) struct $name(u64);
        impl $name {
            pub(crate) const NONE: $name = $name(0);
            #[inline]
            pub(crate) fn is_none(self) -> bool {
                self.0 == 0
            }
            #[inline]
            pub(crate) fn addr(self) -> u64 {
                self.0
            }
        }
    };
}
address! {
    /// The head of a wait record; its arms follow it.
    Round
}
address! {
    /// One link of a wait record.
    Arm
}
address! {
    /// The tail of a ring of arms. Its owner's lock is held by whoever uses it.
    Line
}

impl Round {
    /// # Safety
    /// `address` is 0, or 8-byte aligned memory with a provenance that was exposed, large enough for the head and all arms that
    /// `plus` is asked for. It holds a round once `wait_round_init_at` has run, and stays until no copy of this is used.
    #[inline]
    pub(crate) unsafe fn at(address: u64) -> Round {
        Round(address)
    }
    #[inline]
    fn head(&self) -> &RoundHead {
        assert!(self.0 != 0);
        // SAFETY: not 0, so `at` was promised a head here that outlives this copy. All of it is atomics.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
    #[inline]
    pub(crate) fn ctl(&self) -> &Atomic<u64> {
        &self.head().ctl
    }
    #[inline]
    pub(crate) fn claim(&self) -> &Atomic<u32> {
        &self.head().claim
    }
    #[inline]
    pub(crate) fn bell(&self) -> &Atomic<u32> {
        &self.head().bell
    }
    #[inline]
    pub(crate) fn target(&self) -> &Atomic<u64> {
        &self.head().target
    }
    #[inline]
    pub(crate) fn deadline(&self) -> &Atomic<u64> {
        &self.head().deadline
    }
    /// # Safety
    /// `off` is the place of one of the arms that the memory of this round has room for.
    #[inline]
    pub(crate) unsafe fn plus(self, off: u64) -> Arm {
        Arm(self.0.wrapping_add(off))
    }
}
impl Arm {
    #[inline]
    fn links(&self) -> &ArmLinks {
        assert!(self.0 != 0);
        // SAFETY: not 0, so this came from `plus`, and the memory of its round outlives this copy. All of it is atomics.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
    #[inline]
    pub(crate) fn prev(&self) -> &Link {
        &self.links().prev
    }
    #[inline]
    pub(crate) fn next(&self) -> &Link {
        &self.links().next
    }
    #[inline]
    pub(crate) fn line(&self) -> &Atomic<u64> {
        &self.links().line
    }
    #[inline]
    pub(crate) fn meta(&self) -> &Atomic<u64> {
        &self.links().meta
    }
    /// # Safety
    /// `off` is the place of this arm in its round.
    #[inline]
    pub(crate) unsafe fn minus(self, off: u64) -> Round {
        Round(self.0.wrapping_sub(off))
    }
}
address! {
    /// One entry of the list of locks that an unwinding thread would have to poison. It lies in the frame that holds the lock.
    Node
}
impl Node {
    /// # Safety
    /// The node stays where it is until no copy of this is used, and only this thread links it.
    #[inline]
    pub(crate) unsafe fn of(node: &MutexUnwindNode) -> Node {
        Node(std::ptr::from_ref(node).expose_provenance() as u64)
    }
    #[inline]
    fn words(&self) -> &MutexUnwindNode {
        assert!(self.0 != 0);
        // SAFETY: not 0, so this came from `of`, whose caller promised that the node outlives this copy. All of it is atomics.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
    #[inline]
    pub(crate) fn prev(&self) -> &Atomic<u64> {
        &self.words().prev
    }
    #[inline]
    pub(crate) fn state_a(&self) -> &Atomic<u64> {
        &self.words().state_a
    }
    #[inline]
    pub(crate) fn owner_a(&self) -> &Atomic<u64> {
        &self.words().owner_a
    }
    #[inline]
    pub(crate) fn depth(&self) -> &Atomic<u64> {
        &self.words().depth
    }
    #[inline]
    pub(crate) fn wake_a(&self) -> &Atomic<u64> {
        &self.words().wake_a
    }
    #[inline]
    pub(crate) fn wake_b(&self) -> &Atomic<u64> {
        &self.words().wake_b
    }
}
const _: () = {
    assert!(size_of::<MutexUnwindNode>() as u64 == MUTEX_NODE_BYTES);
    assert!(std::mem::offset_of!(MutexUnwindNode, state_a) as u64 == MUTEX_NODE_STATE);
    assert!(std::mem::offset_of!(MutexUnwindNode, owner_a) as u64 == MUTEX_NODE_OWNER);
    assert!(std::mem::offset_of!(MutexUnwindNode, depth) as u64 == MUTEX_NODE_DEPTH);
    assert!(std::mem::offset_of!(MutexUnwindNode, wake_a) as u64 == MUTEX_NODE_WAKE_A);
    assert!(std::mem::offset_of!(MutexUnwindNode, wake_b) as u64 == MUTEX_NODE_WAKE_B);
    #[cfg(not(loom))]
    assert!(size_of::<WaitFlagRoundBuf>() as u64 == WAIT_ROUND_BYTES + 2 * WAIT_ARM_BYTES);
    #[cfg(not(loom))]
    assert!(align_of::<WaitFlagRoundBuf>() as u64 == WAIT_ROUND_ALIGN);
};

/// What a [`Mutex`] guards. Only the thread that holds the lock may be at it.
pub(crate) struct MutexSlot<T>(
    std::cell::UnsafeCell<T>,
    #[cfg(loom)] loom::cell::UnsafeCell<()>,
);
// SAFETY: a `Mutex` lends the value to one thread at a time, so sharing the lock moves the value between threads at most.
unsafe impl<T: Send> Sync for MutexSlot<T> {}
impl<T> std::fmt::Debug for MutexSlot<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MutexSlot")
    }
}
impl<T> MutexSlot<T> {
    pub(crate) fn new(value: T) -> MutexSlot<T> {
        MutexSlot(
            std::cell::UnsafeCell::new(value),
            #[cfg(loom)]
            loom::cell::UnsafeCell::new(()),
        )
    }
    pub(crate) fn into_inner(self) -> T {
        self.0.into_inner()
    }
    /// # Safety
    /// The caller holds the lock, and lends the value once at a time.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn lent(&self) -> &mut T {
        // loom looks whether the one before has let go in an order that this thread sees.
        #[cfg(loom)]
        self.1.with_mut(|_| ());
        // SAFETY: the caller promises that nobody else is at it.
        unsafe { &mut *self.0.get() }
    }
    pub(crate) fn addr(&self) -> u64 {
        self.0.get().expose_provenance() as u64
    }
}
/// Room in the frame of a waiter for a round and two arms.
#[cfg(not(loom))]
#[repr(C, align(32))]
pub(crate) struct WaitFlagRoundBuf([std::sync::atomic::AtomicU64; 12]);
#[cfg(not(loom))]
impl WaitFlagRoundBuf {
    pub(crate) fn new() -> WaitFlagRoundBuf {
        WaitFlagRoundBuf([const { std::sync::atomic::AtomicU64::new(0) }; 12])
    }
    fn place(&self) -> u64 {
        std::ptr::from_ref(self).expose_provenance() as u64
    }
}
/// loom sees the end of the frame as a free.
#[cfg(loom)]
pub(crate) struct WaitFlagRoundBuf(u64);
#[cfg(loom)]
impl WaitFlagRoundBuf {
    pub(crate) fn new() -> WaitFlagRoundBuf {
        WaitFlagRoundBuf(os::alloc(96, 32))
    }
    fn place(&self) -> u64 {
        self.0
    }
}
#[cfg(loom)]
impl Drop for WaitFlagRoundBuf {
    fn drop(&mut self) {
        // SAFETY: loom looks whether anyone comes after this.
        unsafe { os::free(self.0, 32) }
    }
}
impl Round {
    /// # Safety
    /// As for [`Round::at`]; the buffer has room for two arms.
    #[inline]
    pub(crate) unsafe fn of(buf: &WaitFlagRoundBuf) -> Round {
        Round(buf.place())
    }
}
impl Line {
    /// # Safety
    /// As for [`Line::at`], for a word that is borrowed now and stays as long as the line is used.
    #[inline]
    pub(crate) unsafe fn of(word: &Atomic<u64>) -> Line {
        Line(os::address(word))
    }
    /// # Safety
    /// `address` is 0, or memory of 8 bytes with a provenance that was exposed, 8-byte aligned unless only
    /// `wait_line_unlink` gets it. It stays until no copy of this is used, and every use happens under one lock.
    #[inline]
    pub(crate) unsafe fn at(address: u64) -> Line {
        Line(address)
    }
    #[inline]
    pub(crate) fn tail(&self) -> &Link {
        assert!(self.0 != 0);
        // SAFETY: not 0, so `at` was promised a line here that outlives this copy.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
}

/// The box of a [`Shared`]: the count, and behind it the value at an offset that depends on its alignment. Its address is never 0:
/// the type says so, and only the two functions that make one look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Boxed(std::num::NonZeroU64);
impl Boxed {
    /// # Safety
    /// `address` is from `os::alloc` with room for a count, or what `addr` gave for a box whose count is above 0. 0 stops here.
    #[inline]
    pub(crate) unsafe fn at(address: u64) -> Boxed {
        Boxed(std::num::NonZeroU64::new(address).expect("std.sync.shared_check_live"))
    }
    /// Blood asks after it has the address. Here it cannot be 0 any more.
    #[inline]
    pub(crate) const fn is_none(self) -> bool {
        false
    }
    #[inline]
    pub(crate) fn addr(self) -> u64 {
        self.0.get()
    }
    #[inline]
    pub(crate) fn count(&self) -> &Atomic<u64> {
        // SAFETY: `at` was promised a box that a handle keeps, and it begins with its count.
        unsafe { &*std::ptr::with_exposed_provenance(self.0.get() as usize) }
    }
    fn value<T>(self, off: u64) -> *mut T {
        let place = self.0.get() + off;
        #[cfg(loom)]
        crate::threads::translated::loomed::touch(place as usize);
        assert!(off >= SHARED_BOX_COUNT && place.is_multiple_of(align_of::<T>() as u64));
        std::ptr::with_exposed_provenance_mut(place as usize)
    }
    /// # Safety
    /// The box has room for a `T` at `off`, and nobody else knows it yet.
    pub(crate) unsafe fn put<T>(self, off: u64, value: T) {
        // SAFETY: the caller promises the room, and `value` checks the alignment.
        unsafe { self.value::<T>(off).write(value) }
    }
    /// # Safety
    /// A `T` was put at `off`, it was not taken yet, and nobody looks at it now or later.
    pub(crate) unsafe fn take<T>(self, off: u64) -> T {
        // SAFETY: the caller promises that this is the only one to take it.
        unsafe { self.value::<T>(off).read() }
    }
    /// # Safety
    /// A `T` was put at `off`, and is not taken while the borrow lives.
    pub(crate) unsafe fn view<'a, T>(self, off: u64) -> &'a T {
        // SAFETY: the caller promises that it stays. Whoever shares it only gets a shared borrow.
        unsafe { &*self.value::<T>(off) }
    }
}
/// `std.sync.Shared`. As in Blood it is let go by `release` or `try_unwrap`, and not by going out of scope: there is no `Drop`.
pub struct Shared<T> {
    pub(crate) ptr: Boxed,
    what: std::marker::PhantomData<*const T>,
}
// SAFETY: a handle gives shared borrows of the value to any thread, and the value itself to the last one.
unsafe impl<T: Send + Sync> Send for Shared<T> {}
// SAFETY: as above.
unsafe impl<T: Send + Sync> Sync for Shared<T> {}
impl<T> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shared({:#x})", self.ptr.addr())
    }
}
impl<T> Shared<T> {
    pub(crate) fn of(ptr: Boxed) -> Shared<T> {
        Shared {
            ptr,
            what: std::marker::PhantomData,
        }
    }
}
/// What may go to another thread, and what several may look at.
pub trait Portable: Send {}
impl<T: Send> Portable for T {}
pub trait Shareable: Sync {}
impl<T: Sync + ?Sized> Shareable for T {}

/// `std.cell.Cell`: a value that one thread changes through a shared borrow. Rust has the same.
pub struct Cell<T>(std::cell::Cell<T>);
impl<T> std::fmt::Debug for Cell<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cell")
    }
}
impl<T: Copy> Cell<T> {
    #[inline]
    pub fn new(value: T) -> Cell<T> {
        Cell(std::cell::Cell::new(value))
    }
    #[inline]
    pub fn get(&self) -> T {
        self.0.get()
    }
    #[inline]
    pub fn set(&self, value: T) {
        self.0.set(value);
    }
    #[inline]
    pub fn replace(&self, value: T) -> T {
        self.0.replace(value)
    }
    #[inline]
    pub fn into_inner(self) -> T {
        self.0.into_inner()
    }
}
