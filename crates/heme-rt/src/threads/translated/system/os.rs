//! What the trial has by hand: the calls of the system. `WaitSys` of std/rt/futex.blood, and the waits and wakes that Blood's
//! compiler provides (`park_u32`, `wake_one_u32`, `wake_all_u32`).
use crate::threads::translated::*;

pub fn errno(_fallback: i32) -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(_fallback)
}
pub fn yield_now() {
    #[cfg(loom)]
    loom::thread::yield_now();
    #[cfg(not(loom))]
    std::thread::yield_now();
}
/// A number of this thread that no other living thread has.
#[cfg(not(loom))]
pub fn thread_id() -> u64 {
    thread_local!(static HERE: u8 = const { 0 });
    HERE.with(|h| std::ptr::from_ref(h).addr() as u64)
}
/// What a thread sleeps on: 32 bits that the kernel compares.
pub trait Futex {
    fn load(&self, order: std::sync::atomic::Ordering) -> u32;
    /// The address of the 32 bits, for the kernel.
    fn place(&self) -> usize;
    fn pointer(&self) -> *mut u32 {
        std::ptr::with_exposed_provenance_mut(self.place())
    }
}
impl Futex for Atomic<u32> {
    #[inline(always)]
    fn load(&self, order: std::sync::atomic::Ordering) -> u32 {
        Atomic::load(self, order)
    }
    #[inline(always)]
    fn place(&self) -> usize {
        address32(self) as usize
    }
}
/// The lower half of a word that others change as 64 bits. Blood reads it as 32 bits, which the rules of Rust and LLVM do not allow while
/// somebody writes all 64. Here the program reads the whole word. Only the kernel looks at the half.
pub struct LowerHalf<'a>(pub &'a Atomic<u64>);
const _: () = assert!(cfg!(target_endian = "little"), "the lower half comes first");
impl Futex for LowerHalf<'_> {
    #[inline(always)]
    fn load(&self, order: std::sync::atomic::Ordering) -> u32 {
        self.0.load(order) as u32
    }
    #[inline(always)]
    fn place(&self) -> usize {
        address(self.0) as usize
    }
}
/// The cached kind of the processor in `RtRoot`.
static HOST_CPU: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn host_cpu_word() -> u64 {
    HOST_CPU.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_host_cpu_word(word: u64) {
    HOST_CPU.store(word, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(loom)]
pub use crate::threads::translated::loomed::{
    alloc, fence, free, monotonic_ns, park, thread_id, wake_all, wake_all_at, wake_one,
};
pub use crate::threads::translated::system::hand::*;
#[cfg(not(loom))]
pub use futex_calls::*;
#[cfg(not(loom))]
mod futex_calls {
    use crate::threads::translated::*;
    #[cfg(target_os = "macos")]
    mod c {
        use std::ffi::{c_int, c_void};
        unsafe extern "C" {
            pub fn os_sync_wait_on_address(
                addr: *mut c_void,
                value: u64,
                size: usize,
                flags: u32,
            ) -> c_int;
            pub fn os_sync_wake_by_address_any(addr: *mut c_void, size: usize, flags: u32)
            -> c_int;
            pub fn os_sync_wake_by_address_all(addr: *mut c_void, size: usize, flags: u32)
            -> c_int;
        }
    }

    /// Sleeps while `word` is `expected`. May return for no reason.
    pub fn park(word: &impl Futex, expected: u32) {
        #[cfg(target_os = "macos")]
        // SAFETY: `word` is borrowed, so its four bytes stay in place until the call returns.
        let _ = unsafe { c::os_sync_wait_on_address(word.pointer().cast(), expected.into(), 4, 0) };
        #[cfg(target_os = "linux")]
        // SAFETY: as above, and no time is given.
        let _ = unsafe {
            libc::syscall(
                libc::SYS_futex,
                word.pointer(),
                libc::FUTEX_WAIT | libc::FUTEX_PRIVATE_FLAG,
                expected,
                std::ptr::null::<libc::timespec>(),
            )
        };
    }
    pub fn wake_one(word: &Atomic<u32>) {
        wake(word, false);
    }
    pub fn wake_all(word: &Atomic<u32>) {
        wake(word, true);
    }
    /// Wakes who sleeps at an address. Nothing has to be there any more.
    pub fn wake_all_at(address: u64) {
        #[cfg(target_os = "macos")]
        // SAFETY: the call uses the address as a name only.
        let _ = unsafe {
            c::os_sync_wake_by_address_all(
                std::ptr::with_exposed_provenance_mut(address as usize),
                4,
                0,
            )
        };
        #[cfg(target_os = "linux")]
        // SAFETY: as above.
        let _ = unsafe {
            libc::syscall(
                libc::SYS_futex,
                std::ptr::with_exposed_provenance::<u32>(address as usize),
                libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
                i32::MAX,
            )
        };
    }
    fn wake(word: &Atomic<u32>, all: bool) {
        #[cfg(target_os = "macos")]
        // SAFETY: only the address is used, and `word` is borrowed. That nobody sleeps there is not an error here.
        let _ = unsafe {
            if all {
                c::os_sync_wake_by_address_all(word.pointer().cast(), 4, 0)
            } else {
                c::os_sync_wake_by_address_any(word.pointer().cast(), 4, 0)
            }
        };
        #[cfg(target_os = "linux")]
        // SAFETY: only the address is used, and `word` is borrowed.
        let _ = unsafe {
            libc::syscall(
                libc::SYS_futex,
                word.pointer(),
                libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG,
                if all { i32::MAX } else { 1 },
            )
        };
    }
}
// ----- what stage 1 adds

/// `rt_trap`. It never returns, but Blood does not say so in its type, and has statements after it. A fatal one ends the process: Blood unwinds from none of those either.
#[cold]
#[inline(never)]
pub fn trap(kind: u8, _site: u64) {
    if kind & TRAP_FLAG_FATAL != 0 && cfg!(not(any(test, loom))) {
        eprintln!("trap {}", kind & !TRAP_FLAG_FATAL);
        std::process::abort()
    }
    panic!("trap {}", kind & !TRAP_FLAG_FATAL)
}

const BASE_WORD: u64 = 8;
/// `cell_alloc_aligned`: the address, or 0. As in Blood, a block of a larger alignment keeps where it began in the word before it.
#[cfg(not(loom))]
pub fn alloc(bytes: u64, align: u64) -> u64 {
    if align > 16 && (!align.is_power_of_two() || bytes > u64::MAX - BASE_WORD - align) {
        return 0;
    }
    let total = if align <= 16 {
        bytes
    } else {
        bytes + align + BASE_WORD
    };
    // SAFETY: `malloc` takes any size.
    let base = unsafe { libc::malloc(total as usize) }.expose_provenance() as u64;
    if base == 0 {
        return 0;
    }
    #[cfg(test)]
    rt::testing::note(total as usize);
    if align <= 16 {
        return base;
    }
    let cell = (base + BASE_WORD + (align - 1)) & align.wrapping_neg();
    // SAFETY: `cell - BASE_WORD` lies in the block: it is at least `base`, and `total` has room for it. Blocks of `malloc` are
    // aligned to 16.
    unsafe {
        std::ptr::with_exposed_provenance_mut::<u64>((cell - BASE_WORD) as usize).write(base)
    };
    cell
}
/// `cell_free_aligned`.
/// # Safety
/// `cell` is 0 or came from [`alloc`] with this `align`, and nothing uses the memory after this.
#[cfg(not(loom))]
pub unsafe fn free(cell: u64, align: u64) {
    if cell == 0 {
        return;
    }
    let base = if align <= 16 {
        cell
    } else {
        // SAFETY: `alloc` wrote where the block began there when `align` is larger than 16.
        unsafe { std::ptr::with_exposed_provenance::<u64>((cell - BASE_WORD) as usize).read() }
    };
    // SAFETY: this is what `malloc` gave, and the caller promises that nobody uses it any more.
    unsafe { libc::free(std::ptr::with_exposed_provenance_mut(base as usize)) }
}

/// What a `Mutex` tells the pool before it sleeps, and after.
#[cfg(not(loom))]
pub fn enter_blocking() -> BlockToken {
    crate::threads::translated::enter_blocking(BlockKind::ContendedMutex)
}
#[cfg(not(loom))]
pub fn exit_blocking(token: BlockToken) {
    crate::threads::translated::exit_blocking(token);
}
#[cfg(not(loom))]
pub fn host_wait_slice_ns() -> u64 {
    pool_host_wait_slice_ns()
}
#[cfg(not(loom))]
pub fn block_hint() {
    pool_block_hint();
}
// The models of loom have no pool.
#[cfg(loom)]
pub fn enter_blocking() -> u64 {
    0
}
#[cfg(loom)]
pub fn exit_blocking(_token: u64) {}
#[cfg(loom)]
pub fn host_wait_slice_ns() -> u64 {
    0
}
#[cfg(loom)]
pub fn block_hint() {}
#[cfg(not(loom))]
pub fn pool_yield_now() {
    crate::threads::translated::pool_yield_now();
}
#[cfg(loom)]
pub fn pool_yield_now() {
    yield_now();
}
/// Only the machine that Blood runs its tests on has fibers.
pub fn fibers_active() -> bool {
    false
}
/// The count of steps of that machine. 0 in a native program.
#[inline(always)]
pub fn steps() -> u64 {
    0
}

// ----- what stage 2 adds

/// The address of a counter of a test.
pub fn address32(word: &Atomic<u32>) -> u64 {
    address(word)
}
/// The address of a word, for those who only compare it or keep it as a number.
#[inline]
pub fn address<T: Prim>(word: &Atomic<T>) -> u64 {
    std::ptr::from_ref(word).expose_provenance() as u64
}
#[cfg(not(loom))]
pub use words::*;
#[cfg(not(loom))]
mod words {
    pub use crate::monotonic_ns;
    /// Rust has no relaxed fence. In Blood there is one, and it does nothing.
    #[inline]
    pub fn fence(order: std::sync::atomic::Ordering) {
        if order != std::sync::atomic::Ordering::Relaxed {
            std::sync::atomic::fence(order);
        }
    }
}
/// How often a lock is looked at again before the thread sleeps. loom tries every order of the looks, so there it is none.
pub const LOCK_SPINS: u32 = if cfg!(loom) { 0 } else { 40 };

// The lock checker of Blood is a later stage. It is off in a program that does not ask for it.
#[inline(always)]
pub fn lockdep_maybe_on() -> bool {
    false
}
#[inline(always)]
pub fn lockdep_maybe_retire() -> bool {
    false
}
#[inline(always)]
pub fn lockdep_active_tls() -> bool {
    false
}
pub fn lockdep_before_lock(_key: u64) -> u64 {
    0
}
pub fn lockdep_before_lock_id(_id: u64) -> u64 {
    0
}
pub fn lockdep_prepare_try_lock() -> u64 {
    0
}
pub fn lockdep_prepare_try_lock_id(_id: u64) -> u64 {
    0
}
pub fn lockdep_read_id_key(_id: u64) -> u64 {
    0
}
pub fn lockdep_after_acquire(_ts: u64, _key: u64) {}
pub fn lockdep_on_unlock(_key: u64) {}
pub fn lockdep_retire_if_ready(_key: u64) {}
pub fn lockdep_retire_range_if_ready(_base: u64, _size: u64) {}

pub use crate::threads::translated::scopes::{
    cancel_coop_arm, cancel_poll_trackable, cancel_scope_state,
};
/// `hub` is what `cancel_coop_arm` answered.
pub fn cancel_coop_unregister(hub: u64, arm: Arm) {
    // SAFETY: the wait began in this scope, so its hub is there until the wait has ended.
    crate::threads::translated::scopes::cancel_coop_unregister(unsafe { Hub::at(hub) }, arm);
}
/// Two words that a process has once. In Blood they lie in `RtRoot`.
pub fn root_unique_id() -> &'static Atomic<u64> {
    os::root(ROOT_UNIQUE_ID)
}
pub fn root_process_seed() -> &'static Atomic<u64> {
    os::root(376)
}
