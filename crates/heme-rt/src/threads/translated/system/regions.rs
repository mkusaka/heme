//! The memory of the pool. An address in it is a number with a kind, as in Blood: 0 is "none", copies are free, and everything
//! behind it is an atomic, so threads that meet there never race.
//!
//! `at` promises that the memory is there as long as somebody has the address. Every access after that checks that it stays
//! inside of the record. The page, the chunks and the rings are never given back once other threads can see them.
use crate::threads::translated::*;

macro_rules! region {
    ($(#[$doc:meta])* $name:ident, $bytes:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub(crate) struct $name(u64);
        #[allow(dead_code)]
        impl $name {
            pub(crate) const NONE: $name = $name(0);
            pub(crate) const BYTES: u64 = $bytes;
            /// # Safety
            /// `address` is 0, or a multiple of 8 with an exposed provenance over `BYTES` bytes of atomics, and they stay until no
            /// copy of the address is used.
            #[inline(always)]
            pub(crate) unsafe fn at(address: u64) -> $name {
                $name(address)
            }
            /// A record inside of a larger one.
            #[inline(always)]
            pub(crate) fn within(part: Part) -> $name {
                assert!(part.bytes == Self::BYTES);
                $name(part.address)
            }
            #[inline(always)]
            pub(crate) fn addr(self) -> u64 {
                self.0
            }
            #[inline(always)]
            pub(crate) fn is_none(self) -> bool {
                self.0 == 0
            }
            #[inline(always)]
            pub(crate) fn part(self, offset: u64, bytes: u64) -> Part {
                assert!(self.0 != 0 && offset % 8 == 0 && bytes <= Self::BYTES && offset <= Self::BYTES - bytes);
                Part { address: self.0 + offset, bytes }
            }
            #[inline(always)]
            pub(crate) fn word(self, offset: u64) -> Word {
                assert!(self.0 != 0 && offset % 4 == 0 && offset <= Self::BYTES - 4);
                Word(self.0 + offset)
            }
            #[inline(always)]
            pub(crate) fn w64(&self, offset: u64) -> &'static Atomic<u64> {
                assert!(self.0 != 0 && offset % 8 == 0 && offset <= Self::BYTES - 8);
                // SAFETY: `at` promised atomics over all `BYTES`, and the offset is inside and aligned.
                unsafe { &*std::ptr::with_exposed_provenance((self.0 + offset) as usize) }
            }
            #[inline(always)]
            pub(crate) fn w32(&self, offset: u64) -> &'static Atomic<u32> {
                assert!(self.0 != 0 && offset % 4 == 0 && offset <= Self::BYTES - 4);
                // SAFETY: as above.
                unsafe { &*std::ptr::with_exposed_provenance((self.0 + offset) as usize) }
            }
        }
    };
}
/// A piece of a record that was checked to be inside of it.
pub(crate) struct Part {
    pub(crate) address: u64,
    pub(crate) bytes: u64,
}
region! {
    /// The page of the pool.
    Page, POOL_PAGE_BYTES
}
region! {
    /// The words of 64 more slots.
    Chunk, POOL_CHUNK_BYTES
}
region! {
    /// The deque of one slot.
    Dq, DQ_BYTES
}
region! {
    /// The counters of one slot.
    Stats, POOL_SLOT_STATS_STRIDE
}
region! {
    /// The jobs of a deque, and a stamp for each behind them.
    Ring, RING_BLOCK_BYTES
}
region! {
    /// The same for the injector.
    Inj, INJ_SLOTS * 72
}
region! {
    /// The stamps behind the jobs of the injector.
    InjStamps, INJ_SLOTS * 8
}
region! {
    /// The stamps behind the jobs of a ring.
    Stamps, RING_BLOCK_BYTES - (RING_SLOTS << 6)
}
region! {
    /// One job.
    Slot, 64
}
region! {
    /// What a carrier keeps about itself.
    Ctx, 136
}
region! {
    /// A job that runs.
    Frame, 88
}
region! {
    /// Words that a step gives back to its caller.
    Env, 40
}
region! {
    /// The head of a job of the blocking pool, and the first five words of its environment.
    BlkNode, BLK_NODE_ENV + JOB_INLINE
}
region! {
    /// The words of a thread.
    Tls, 512
}
const _: () = assert!(RING_SLOTS * 72 == RING_BLOCK_BYTES);

/// The address of one word, or 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Word(u64);
impl Word {
    /// A word that a process has once.
    #[inline(always)]
    pub(crate) fn stays(word: &'static Atomic<u64>) -> Word {
        Word(os::address(word))
    }
    pub(crate) const NONE: Word = Word(0);
    /// # Safety
    /// As for a region, over the 8 bytes (or 4 bytes, when only `r32` is used) at `address`.
    #[inline(always)]
    pub(crate) unsafe fn at(address: u64) -> Word {
        Word(address)
    }
    #[inline(always)]
    pub(crate) fn addr(self) -> u64 {
        self.0
    }
    #[inline(always)]
    pub(crate) fn is_none(self) -> bool {
        self.0 == 0
    }
    #[inline(always)]
    pub(crate) fn r64(&self) -> &'static Atomic<u64> {
        assert!(self.0 != 0 && self.0 % 8 == 0);
        // SAFETY: `at` or `word` promised the word. A word of 4 bytes is only made for a futex or a lock, and is read by `r32`.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
    #[inline(always)]
    pub(crate) fn r32(&self) -> &'static Atomic<u32> {
        assert!(self.0 != 0 && self.0 % 4 == 0);
        // SAFETY: as above.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
}

/// `rt_load_u64` and `rt_store_u64` of Blood: a word that only one thread writes.
pub(crate) trait Plain {
    fn get(&self) -> u64;
    fn set(&self, value: u64);
}
impl Plain for Atomic<u64> {
    #[inline(always)]
    fn get(&self) -> u64 {
        self.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[inline(always)]
    fn set(&self, value: u64) {
        self.store(value, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A record in the frame of a function, whose address is given to others.
#[repr(C, align(64))]
pub(crate) struct Words<const N: usize>([Atomic<u64>; N]);
impl<const N: usize> Words<N> {
    #[inline(always)]
    pub(crate) fn new(values: [u64; N]) -> Words<N> {
        Words(values.map(Atomic::<u64>::new))
    }
    #[inline(always)]
    fn address(&self, bytes: u64) -> u64 {
        assert!(N as u64 * 8 >= bytes);
        let at = std::ptr::from_ref(self).expose_provenance();
        #[cfg(loom)]
        loomed::own(at, N * 8);
        at as u64
    }
}
#[cfg(loom)]
impl<const N: usize> Drop for Words<N> {
    fn drop(&mut self) {
        loomed::disown(std::ptr::from_ref(self).addr());
    }
}
impl Words<17> {
    pub(crate) fn ctx(slot: u64, is_blk: u64, page: u64) -> Words<17> {
        let mut w = [0; 17];
        w[(WCTX_PAGE / 8) as usize] = page;
        w[(WCTX_SLOT / 8) as usize] = slot;
        w[(WCTX_IS_BLK / 8) as usize] = is_blk;
        w[(WCTX_EXEC_D / 8) as usize] = HELP_DEPTH_MAX;
        Words::new(w)
    }
}
macro_rules! in_frame {
    ($($name:ident)*) => {$(
        impl $name {
            /// # Safety
            /// `words` stays where it is until no copy of the address is used.
            #[inline(always)]
            pub(crate) unsafe fn of<const N: usize>(words: &Words<N>) -> $name {
                $name(words.address(if N == 3 { 24 } else { Self::BYTES }))
            }
        }
    )*};
}
in_frame! { Ctx Frame Env }
impl Word {
    /// # Safety
    /// As for the records.
    #[inline(always)]
    pub(crate) unsafe fn of<const N: usize>(words: &Words<N>) -> Word {
        Word(words.address(8))
    }
}
impl Tls {
    #[inline(always)]
    pub(crate) fn here() -> Tls {
        Tls(os::tls_address())
    }
}
region! {
    /// The tree of cancellation below one scope.
    Hub, size_of::<CancelHub>() as u64
}
region! {
    /// A thread that a cancel wakes.
    WNode, size_of::<CancelWaitCore>() as u64
}
impl Hub {
    /// # Safety
    /// The hub stays where it is, and is on no list any more when it goes away. Nobody uses the address after that.
    #[inline(always)]
    pub(crate) unsafe fn of(slot: &CancelHubSlot) -> Hub {
        let at = std::ptr::from_ref(slot).expose_provenance();
        Hub(at as u64)
    }
    #[inline(always)]
    pub(crate) fn view(self) -> &'static CancelHub {
        assert!(self.0 != 0);
        // SAFETY: `at` or `of` promised the hub. Others write only its atomics.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
}
impl WNode {
    /// # Safety
    /// The node stays where it is until `cancel_wait_unregister` has returned, and nobody uses the address after that.
    #[inline(always)]
    pub(crate) unsafe fn of(node: &CancelWaitNode) -> WNode {
        let at = std::ptr::from_ref(node).expose_provenance();
        WNode(at as u64)
    }
    #[inline(always)]
    pub(crate) fn view(self) -> &'static CancelWaitCore {
        assert!(self.0 != 0);
        // SAFETY: as for a hub.
        unsafe { &*std::ptr::with_exposed_provenance(self.0 as usize) }
    }
}
impl Word {
    #[inline(always)]
    pub(crate) fn stays32(word: &'static Atomic<u32>) -> Word {
        // SAFETY: a borrow that never ends.
        unsafe { Word::of32(word) }
    }
    /// # Safety
    /// As for `at`, for a word that is borrowed now.
    #[inline(always)]
    pub(crate) unsafe fn of64(word: &Atomic<u64>) -> Word {
        // SAFETY: the caller promises it.
        unsafe { Word::at(os::address(word)) }
    }
    /// # Safety
    /// As for `at`, for a word that is borrowed now.
    #[inline(always)]
    pub(crate) unsafe fn of32(word: &Atomic<u32>) -> Word {
        // SAFETY: the caller promises it.
        unsafe { Word::at(os::address32(word)) }
    }
}
