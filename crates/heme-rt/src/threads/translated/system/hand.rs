//! What the pool asks of the system, of the compiler of Blood, and of parts of its runtime that these programs do not have.
use crate::threads::translated::*;
use std::sync::atomic::Ordering;

// ----- the words of a thread and of the process

#[cfg(loom)]
pub use crate::threads::translated::loomed::{
    root, rt_state_get, rt_state_set, tls_address, tls_get, tls_set,
};
#[cfg(not(loom))]
pub use real::*;
#[cfg(not(loom))]
mod real {
    use crate::threads::translated::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    #[repr(C, align(64))]
    struct Array<const N: usize>([AtomicU64; N]);
    /// `Atomic<u64>` is an `AtomicU64` and nothing else.
    fn as_atomic(word: &AtomicU64) -> &Atomic<u64> {
        const { assert!(size_of::<Atomic<u64>>() == 8 && align_of::<Atomic<u64>>() == 8) };
        // SAFETY: the type is transparent over `AtomicU64`.
        unsafe { &*std::ptr::from_ref(word).cast() }
    }
    thread_local! {
        /// `RtTls`.
        static TLS: Array<64> = const { Array([const { AtomicU64::new(0) }; 64]) };
        /// The cells of `rt_state_get`.
        static STATE: [std::cell::Cell<u64>; 32] = const { [const { std::cell::Cell::new(0) }; 32] };
    }
    #[inline]
    pub fn tls_address() -> u64 {
        TLS.with(|t| std::ptr::from_ref(t).expose_provenance() as u64)
    }
    #[inline]
    pub fn tls_get(offset: u64) -> u64 {
        TLS.with(|t| t.0[(offset / 8) as usize].load(Ordering::Relaxed))
    }
    #[inline]
    pub fn tls_set(offset: u64, value: u64) {
        TLS.with(|t| t.0[(offset / 8) as usize].store(value, Ordering::Relaxed));
    }
    #[inline]
    pub fn rt_state_get(cell: u8) -> u64 {
        STATE.with(|s| s[cell as usize].get())
    }
    #[inline]
    pub fn rt_state_set(cell: u8, value: u64) {
        STATE.with(|s| s[cell as usize].set(value));
    }
    /// `RtRoot`.
    static ROOT: Array<64> = Array([const { AtomicU64::new(0) }; 64]);
    #[inline]
    pub fn root(offset: u64) -> &'static Atomic<u64> {
        as_atomic(&ROOT.0[(offset / 8) as usize])
    }
}
/// What Blood reads before `main`: the width that `BLOOD_THREADS` asks for.
pub fn read_limit() {
    let limit = std::env::var("BLOOD_THREADS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|n| (1..=POOL_MAX_SLOTS).contains(n));
    let _ = root(ROOT_POOL_LIMIT).compare_exchange(
        0,
        limit.unwrap_or(0),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
}
pub fn task_tls_read(offset: u64) -> u64 {
    tls_get(offset)
}
pub fn task_tls_write(offset: u64, value: u64) {
    tls_set(offset, value);
}
/// Without `prof_mark_incomplete`: nothing profiles here.
pub fn tls_clear_reent_flags(mask: u64) {
    tls_set(TLS_FLAGS, tls_get(TLS_FLAGS) & !mask);
}
const TLS_MASK_DEPTH: u64 = 280;
const TLS_CONT_STATE: u64 = 288;
const JOB_INLINE_BIT: u64 = 0x8000_0000_0000_0000;
pub fn interrupt_save_clear() -> (u64, u64) {
    let (mask, state) = (tls_get(TLS_MASK_DEPTH), tls_get(TLS_CONT_STATE));
    if mask != 0 {
        tls_set(TLS_MASK_DEPTH, 0);
    }
    if state != 0 {
        tls_set(TLS_CONT_STATE, 0);
    }
    (mask, state)
}
pub fn interrupt_restore(mask: u64, state: u64) {
    tls_set(TLS_MASK_DEPTH, mask);
    tls_set(TLS_CONT_STATE, state);
}
pub fn job_id_enter(forked_inline: bool) -> u64 {
    let previous = tls_get(TLS_JOB_ID);
    let next = if forked_inline { JOB_INLINE_BIT } else { 0 };
    if previous != next {
        tls_set(TLS_JOB_ID, next);
    }
    previous
}
pub fn job_id_restore(previous: u64) {
    tls_set(TLS_JOB_ID, previous);
}
#[inline]
pub fn pool_tid() -> u64 {
    os::thread_id()
}

// ----- jobs

/// Ends the process when a panic goes through it. In Blood the trap of a job is kept, and its scope goes on with it.
struct Bomb;
impl Drop for Bomb {
    fn drop(&mut self) {
        if std::thread::panicking() {
            not_translated("the recovery after a trap in a job");
        }
    }
}
/// A way that leads to the recovery after a trap (docs/tools/heme-rt.md).
#[cold]
pub fn not_translated(what: &str) -> ! {
    eprintln!("heme-rt: {what} is not translated");
    std::process::abort()
}
/// The code, the environment and its size, as Blood's compiler gives them for a closure.
pub fn parts<F: FnMut()>(run: &mut F) -> (u64, u64, u64) {
    /// # Safety
    /// `env` is the address of a living `F` that nobody else uses, or anything when `F` has no size.
    unsafe fn call<F: FnMut()>(env: u64) {
        let env = if size_of::<F>() == 0 {
            std::ptr::dangling_mut::<F>()
        } else {
            std::ptr::with_exposed_provenance_mut(env as usize)
        };
        // SAFETY: the caller of `call` promises it.
        unsafe { (*env)() }
    }
    let code: unsafe fn(u64) = call::<F>;
    (code as *const ()).expose_provenance();
    (
        (code as *const ()).addr() as u64,
        std::ptr::from_mut(run).expose_provenance() as u64,
        size_of::<F>() as u64,
    )
}
/// # Safety
/// `code` came from [`parts`] or is an `unsafe fn(u64)`, and `env` is what it asks for.
#[inline]
pub unsafe fn job_run(code: u64, env: u64) {
    let bomb = Bomb;
    // SAFETY: the caller promises the type.
    let code: unsafe fn(u64) =
        unsafe { std::mem::transmute(std::ptr::with_exposed_provenance::<()>(code as usize)) };
    // SAFETY: the caller promises the environment.
    unsafe { code(env) };
    std::mem::forget(bomb);
}
pub fn job_run_parts(parts: (u64, u64, u64)) {
    // SAFETY: only called with a closure written in place, which lives until the end of the statement.
    unsafe { job_run(parts.0, parts.1) }
}
pub fn rt_try_run_masked_of(parts: (u64, u64, u64), add_mask: u64, prev_mask: u64) {
    rt_try_run_masked(parts.0, parts.1, add_mask, prev_mask);
}

// ----- memory

pub fn rt_alloc(bytes: u64) -> u64 {
    let at = os::alloc(bytes, 16);
    // Some upstream tests look at bytes that they have not written. Blood freezes such a word; Rust has nothing for it.
    if cfg!(test) && at != 0 {
        // SAFETY: the block was just made, with this size.
        unsafe {
            std::ptr::with_exposed_provenance_mut::<u8>(at as usize).write_bytes(0, bytes as usize)
        };
    }
    at
}
/// `rt_free`, `rt_host_free` and `rt_free_host`.
pub fn rt_free(address: u64) {
    // SAFETY: the pool gives back only what `rt_alloc` made, each block once, by the thread that took it out of its place.
    unsafe { os::free(address, 16) }
}
pub fn rt_host_free(address: u64) {
    rt_free(address);
}
pub fn rt_free_host(address: u64) {
    rt_free(address);
}
/// Nothing guards the blocks here, so this cannot trap.
pub fn rt_try_free(address: u64) -> u8 {
    rt_free(address);
    0
}
/// # Safety
/// Both ranges are valid and do not overlap.
pub unsafe fn copy(to: u64, to_offset: u64, from: u64, from_offset: u64, bytes: u64) {
    let from = std::ptr::with_exposed_provenance::<u8>((from + from_offset) as usize);
    // SAFETY: the caller promises it.
    unsafe {
        std::ptr::copy_nonoverlapping(
            from,
            std::ptr::with_exposed_provenance_mut::<u8>((to + to_offset) as usize),
            bytes as usize,
        )
    }
}
/// # Safety
/// The eight bytes are there. They need not be aligned: the environment of a job is.
pub unsafe fn word_at(address: u64, offset: u64) -> u64 {
    // SAFETY: the caller promises it.
    unsafe {
        std::ptr::with_exposed_provenance::<u64>((address + offset) as usize).read_unaligned()
    }
}
/// # Safety
/// The byte is there.
pub unsafe fn byte_at(address: u64, offset: u64) -> u8 {
    // SAFETY: the caller promises it.
    unsafe { *std::ptr::with_exposed_provenance::<u8>((address + offset) as usize) }
}
/// # Safety
/// The byte is there, and nobody else uses it.
pub unsafe fn set_byte(address: u64, offset: u64, value: u8) {
    // SAFETY: the caller promises it.
    unsafe { *std::ptr::with_exposed_provenance_mut::<u8>((address + offset) as usize) = value }
}
pub fn block_fresh(bytes: u64, align: u64) -> u64 {
    os::alloc(bytes, align)
}
pub fn rt_alloc_host(bytes: u64) -> u64 {
    rt_alloc(bytes)
}
pub fn os_map(bytes: u64) -> u64 {
    #[cfg(loom)]
    return os::alloc(bytes, 64);
    #[cfg(not(loom))]
    map(bytes)
}
#[cfg(not(loom))]
fn map(bytes: u64) -> u64 {
    // SAFETY: a new mapping of its own.
    let at = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            bytes as usize,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANON,
            -1,
            0,
        )
    };
    if at == libc::MAP_FAILED {
        0
    } else {
        at.expose_provenance() as u64
    }
}
pub fn os_unmap(address: u64, bytes: u64) -> i32 {
    if cfg!(loom) {
        return 0;
    }
    // SAFETY: the pool gives back only mappings that no other thread has seen.
    unsafe {
        libc::munmap(
            std::ptr::with_exposed_provenance_mut(address as usize),
            bytes as usize,
        )
    }
}
pub fn pool_ring_alloc(bytes: u64) -> u64 {
    os_map(bytes)
}
pub fn pool_ring_free(address: u64, bytes: u64) {
    if address != 0 {
        os_unmap(address, bytes);
    }
}
pub fn pool_freeze_word_at(word: &Atomic<u64>) -> u64 {
    word.load(Ordering::Relaxed)
}
/// # Safety
/// `address` has room for a snapshot, and only this thread uses it.
pub unsafe fn put_snapshot(address: u64, snapshot: TelemetrySnapshot) {
    // SAFETY: the caller promises it.
    unsafe {
        std::ptr::with_exposed_provenance_mut::<TelemetrySnapshot>(address as usize).write(snapshot)
    }
}
/// # Safety
/// [`put_snapshot`] was called for `address` and nothing took it out since.
pub unsafe fn take_snapshot(address: u64) -> TelemetrySnapshot {
    // SAFETY: the caller promises it.
    unsafe { std::ptr::with_exposed_provenance::<TelemetrySnapshot>(address as usize).read() }
}

// ----- parts of Blood's runtime that are not here: its regions, its caches of blocks, its sanitizer and its profile

pub fn rt_sanitize_flags() -> u64 {
    0
}
pub fn arena_block_new(_cap: u64) -> u64 {
    0
}
pub fn arena_block_free(_base: u64) {}
pub fn arena_release() {}
pub fn buf_flush() {}
pub fn buf_flush_class(_class: u64, _table: u64, _all: bool) {}
pub fn slab_trim_pool(_table: u64, _keep: u64) {}
pub fn rt_latch_slow_free() {}
pub fn rt_prof_active() -> bool {
    false
}
pub fn rt_prof_flush_thread(_end: bool) {}
pub fn rt_prof_job_enter() -> bool {
    false
}
pub fn rt_prof_job_leave() {}
/// What a cancel asks `std.sys.Poll` for, through the words of the thread.
pub fn poll_wake_dispatch(wake: u64) {
    poll_cancel_wake(wake);
}
pub fn poll_cancel_wake(cell: u64) {
    #[cfg(not(loom))]
    super::poll::poll_cancel_wake(cell);
}
/// Only the scope of an export of a C library has a record in the table.
pub fn scope_meta_finish(live: u64) {
    if live == 0 {
        return;
    }
    // SAFETY: the scope that asks holds the word.
    let word = unsafe { Word::at(live) }.r64().load(Ordering::Acquire);
    if word & LIVE_META_BIT != 0 {
        not_translated("the scopes of an export of a C library");
    }
}
// `std/rt/mem.blood`: the mask of a thread.
#[inline(always)]
pub fn interrupt_masked() -> bool {
    let word = tls_get(TLS_MASK_DEPTH);
    word & TLS_MASK_DEPTH_MASK > (word & TLS_SHIELD_MASK) >> 32
}
#[inline(always)]
pub fn interrupt_mask_word() -> u64 {
    tls_get(TLS_MASK_DEPTH)
}
pub fn interrupt_shield_enter(outer: u64) {
    interrupt_shield_leave(outer << 32);
}
pub fn interrupt_shield_leave(outer: u64) {
    let kept = tls_get(TLS_MASK_DEPTH) & !TLS_SHIELD_MASK;
    tls_set(TLS_MASK_DEPTH, kept | outer & TLS_SHIELD_MASK);
}
const TLS_SHIELD_MASK: u64 = 0x7FFF_FFFF_0000_0000;
/// Only a carrier that ended by a trap leaves this mark.
pub fn pool_retire_stranded_if_flagged(page: Page) {
    if !page.is_none() && page.w64(POOL_STRANDED_OFF).load(Ordering::SeqCst) != 0 {
        not_translated("the end of jobs whose carrier trapped");
    }
}
/// The trap of a job ends the process here, so no scope has one.
pub fn pool_wait_check_trap(live: u64, _cell: u64) {
    if live != 0 && live_trap_code(live) != 0 {
        not_translated("the trap of a scope");
    }
}

// ----- the system

pub fn popcount(x: u64) -> u64 {
    x.count_ones().into()
}
pub fn spin_loop_hint() {
    #[cfg(loom)]
    loom::thread::yield_now();
    #[cfg(not(loom))]
    std::hint::spin_loop();
}
pub fn tsys_thread_init() {}
pub fn tsys_yield_now() -> i32 {
    #[cfg(loom)]
    {
        loom::thread::yield_now();
        0
    }
    #[cfg(not(loom))]
    // SAFETY: takes nothing.
    unsafe {
        libc::sched_yield()
    }
}
pub fn tsys_self_id() -> u64 {
    // SAFETY: takes nothing.
    (unsafe { libc::pthread_self() }) as u64
}
pub fn tsys_detach(thread: u64) {
    // SAFETY: the thread detaches itself, once, at its end.
    unsafe { libc::pthread_detach(thread as libc::pthread_t) };
}
pub fn tsys_join(thread: u64) -> i32 {
    // SAFETY: the number was taken out of the ring of ended threads, so nobody else joins it.
    unsafe { libc::pthread_join(thread as libc::pthread_t, std::ptr::null_mut()) }
}
pub fn tsys_config(name: i32) -> i64 {
    // SAFETY: takes no pointers.
    (unsafe { libc::sysconf(name) }) as i64
}
pub fn proc_cpu_ns() -> u64 {
    clock_ns(libc::CLOCK_PROCESS_CPUTIME_ID)
}
fn clock_ns(clock: libc::clockid_t) -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is valid.
    if unsafe { libc::clock_gettime(clock, &mut t) } != 0 {
        0
    } else {
        t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
    }
}
pub fn affinity_cpus() -> u64 {
    #[cfg(target_os = "linux")]
    {
        // SAFETY: the set is valid and as large as said.
        unsafe {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            if libc::sched_getaffinity(0, size_of_val(&set), &mut set) == 0 {
                libc::CPU_COUNT(&set) as u64
            } else {
                0
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    0
}
/// Blood keeps the clock as 32 bits.
pub fn thread_cpu_clock() -> u64 {
    if cfg!(miri) {
        return 0;
    }
    #[cfg(target_os = "linux")]
    {
        let mut id = 0;
        // SAFETY: the calling thread, and a valid place for the id.
        if unsafe { libc::pthread_getcpuclockid(libc::pthread_self(), &mut id) } != 0 {
            0
        } else {
            (id as u32).into()
        }
    }
    #[cfg(target_os = "macos")]
    // SAFETY: takes nothing.
    unsafe { mach::mach_thread_self() }.into()
}
pub fn thread_look(clock: u64) -> (u64, bool) {
    if clock == 0 {
        return (0, false);
    }
    #[cfg(target_os = "linux")]
    return (clock_ns(clock as u32 as i32), false);
    #[cfg(target_os = "macos")]
    {
        let (mut info, mut words) = ([0i32; 10], 10u32);
        // SAFETY: THREAD_BASIC_INFO has ten words, and there is room for them.
        if unsafe { mach::thread_info(clock as u32, 3, info.as_mut_ptr(), &mut words) } != 0 {
            return (0, false);
        }
        let us = (info[0] + info[2]) as u64 * 1_000_000 + (info[1] + info[3]) as u64;
        (us * 1_000, info[6] == 1)
    }
}
pub fn thread_clock_drop(clock: u64) {
    #[cfg(target_os = "macos")]
    if clock != 0 {
        // SAFETY: gives back the right that `mach_thread_self` gave, and the one to the task that this took.
        unsafe {
            let task = mach::task_self_trap();
            mach::mach_port_deallocate(task, clock as u32);
            mach::mach_port_deallocate(task, task);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = clock;
}
#[cfg(target_os = "macos")]
mod mach {
    unsafe extern "C" {
        pub fn mach_thread_self() -> u32;
        pub fn task_self_trap() -> u32;
        pub fn mach_port_deallocate(task: u32, right: u32) -> i32;
        pub fn thread_info(thread: u32, flavor: i32, info: *mut i32, words: *mut u32) -> i32;
    }
}
/// `hw.perflevel0.logicalcpu`, or 0.
pub fn perf_cpus() -> i32 {
    #[cfg(target_os = "macos")]
    {
        let (mut n, mut len) = (0i32, 4);
        // SAFETY: `n` has room for four bytes, and nothing is written to the system.
        let rc = unsafe {
            libc::sysctlbyname(
                c"hw.perflevel0.logicalcpu".as_ptr(),
                std::ptr::from_mut(&mut n).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        if rc == 0 { n } else { 0 }
    }
    #[cfg(not(target_os = "macos"))]
    0
}
pub fn lockdep_thread_exit() {}
/// Looks a few times, and then sleeps until the state is another one.
pub(crate) fn once_spin_or_park(state: Word, expected: u32, spins: u64) -> u64 {
    if spins >= 64 {
        os::park(state.r32(), expected);
        spins
    } else {
        spin_loop_hint();
        spins + 1
    }
}
#[cfg(not(loom))]
unsafe extern "C" {
    fn pthread_attr_setguardsize(attr: *mut libc::pthread_attr_t, bytes: usize) -> i32;
}
/// The most processes and threads that the user may have, or 0 for no limit.
pub fn nproc_soft_limit() -> u64 {
    if cfg!(miri) {
        return 0;
    }
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` is valid.
    if unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut limit) } != 0 || limit.rlim_cur >= 1 << 62
    {
        0
    } else {
        limit.rlim_cur
    }
}
/// `(hi, lo)` divided by `by`: the quotient, or the largest number when it does not fit, and the rest.
pub fn divmod_u128(hi: u64, lo: u64, by: u64) -> (u64, u64) {
    let n = u128::from(hi) << 64 | u128::from(lo);
    (
        u64::try_from(n / u128::from(by)).unwrap_or(u64::MAX),
        (n % u128::from(by)) as u64,
    )
}
/// The text of a small file of the system, or nothing.
pub fn telemetry_read_small(path: impl std::ops::Deref<Target = str>) -> Str {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut text = Vec::new();
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(if cfg!(miri) {
            0
        } else {
            libc::O_NONBLOCK | libc::O_NOFOLLOW
        })
        .open(&*path);
    if let Ok(f) = file {
        // What was read before a read failed does not count.
        if f.take(TELEMETRY_READ_MAX).read_to_end(&mut text).is_err() {
            text.clear();
        }
    }
    Str::from(String::from_utf8_lossy(&text).into_owned())
}
#[cfg(not(loom))]
extern "C" fn thread_entry(arg: *mut libc::c_void) -> *mut libc::c_void {
    pool_thread_entry(arg.addr() as u64);
    std::ptr::null_mut()
}
/// The models start their threads themselves.
#[cfg(loom)]
pub fn spawn_worker_raw_publish(_arg: u64, _page: Page, _slot: u64, _created: u64) -> bool {
    false
}
/// How a carrier is started: its stack, the guard below it, and on macOS its class.
/// # Safety
/// `a` has room for the attributes, and the caller destroys them.
#[cfg(not(loom))]
unsafe fn attributes(a: *mut libc::pthread_attr_t) -> bool {
    // SAFETY: the caller gives the room, and the calls only fill it.
    unsafe {
        let sized = libc::pthread_attr_init(a) == 0
            && libc::pthread_attr_setstacksize(a, WORKER_STACK_BYTES as usize) == 0
            && pthread_attr_setguardsize(a, WORKER_GUARD_BYTES as usize) == 0;
        #[cfg(target_os = "macos")]
        if sized {
            libc::pthread_attr_set_qos_class_np(a, libc::qos_class_t::QOS_CLASS_USER_INITIATED, 0);
        }
        sized
    }
}
#[cfg(all(test, not(loom)))]
pub fn carrier_guard_bytes() -> Option<usize> {
    unsafe extern "C" {
        fn pthread_attr_getguardsize(attr: *const libc::pthread_attr_t, bytes: *mut usize) -> i32;
    }
    let (mut attr, mut bytes) = (std::mem::MaybeUninit::uninit(), 0);
    // SAFETY: there is room for both, and the attributes are destroyed after the last use.
    unsafe {
        let ok = attributes(attr.as_mut_ptr())
            && pthread_attr_getguardsize(attr.as_ptr(), &mut bytes) == 0;
        libc::pthread_attr_destroy(attr.as_mut_ptr());
        ok.then_some(bytes)
    }
}
/// Starts a carrier. The word at `created` becomes 1 when there is a thread, and the slot is published at once.
#[cfg(not(loom))]
pub fn spawn_worker_raw_publish(arg: u64, page: Page, slot: u64, created: u64) -> bool {
    let mut attr = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    let a = attr.as_mut_ptr();
    // SAFETY: `a` is set up first and given back at the end, and the entry takes a number.
    let ok = unsafe {
        if cfg!(miri) {
            // Miri knows no guard pages.
            let mut thread = std::mem::zeroed();
            return started(
                libc::pthread_create(
                    &mut thread,
                    std::ptr::null(),
                    thread_entry,
                    std::ptr::without_provenance_mut(arg as usize),
                ) == 0,
                page,
                slot,
                created,
            );
        }
        let sized = attributes(a);
        let mut thread = std::mem::zeroed();
        let ok = sized
            && libc::pthread_create(
                &mut thread,
                a,
                thread_entry,
                std::ptr::without_provenance_mut(arg as usize),
            ) == 0;
        libc::pthread_attr_destroy(a);
        ok
    };
    started(ok, page, slot, created)
}
#[cfg(not(loom))]
fn started(ok: bool, page: Page, slot: u64, created: u64) -> bool {
    if ok {
        if created != 0 {
            // SAFETY: the caller keeps the word in its frame.
            unsafe { Word::at(created) }
                .r64()
                .store(1, Ordering::SeqCst);
        }
        if !page.is_none() {
            pool_publish_slot_on(page, slot);
        }
    }
    ok
}
/// Blood calls the hook through its address, so that a program without a pool does not link it. Here the address only says that it is there.
pub fn pool_hook_addr() -> u64 {
    1
}
#[cfg(test)]
type Reader = Box<dyn Fn(&[u8]) -> (u8, Vec<u8>)>;
#[cfg(test)]
thread_local!(static READER: std::cell::RefCell<Option<Reader>> = const { std::cell::RefCell::new(None) });
#[cfg(test)]
pub fn set_cgroup_reader(reader: Option<Reader>) {
    READER.with(|r| *r.borrow_mut() = reader);
}
/// The line that the table of mounts has for the control groups, where it is known without reading the table: the process is in groups of version 2
/// only, and `/sys/fs/cgroup` is the root of them all, which has the number 1. In a container it is another directory. The kernel writes the whole
/// table for each reader, and that took a tenth of the time of a short program.
#[cfg(target_os = "linux")]
pub fn cgroup_plain_mount(groups: &[u8]) -> Option<&'static [u8]> {
    #[cfg(test)]
    if READER.with(|r| r.borrow().is_some()) {
        return None;
    }
    const CGROUP2_SUPER_MAGIC: u64 = 0x6367_7270;
    // Miri does not know `statfs`.
    if cfg!(miri)
        || !groups.starts_with(b"0::/")
        || groups.iter().filter(|b| **b == b'\n').count() != 1
    {
        return None;
    }
    let at = c"/sys/fs/cgroup".as_ptr();
    let mut kind = std::mem::MaybeUninit::<libc::statfs>::uninit();
    let mut file = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `at` is a C string, and both answers have room. They are read only after the call has filled them.
    let plain = unsafe {
        libc::statfs(at, kind.as_mut_ptr()) == 0
            && kind.assume_init_ref().f_type as u64 == CGROUP2_SUPER_MAGIC
            && libc::stat(at, file.as_mut_ptr()) == 0
            && file.assume_init_ref().st_ino == 1
    };
    plain.then_some(b"0 0 0:0 / /sys/fs/cgroup rw - cgroup2 cgroup2 rw\n")
}
#[cfg(not(target_os = "linux"))]
pub fn cgroup_plain_mount(_groups: &[u8]) -> Option<&'static [u8]> {
    None
}
/// Reads a file of the control groups. The buffer is one of Rust's, and not of a region.
pub fn cgroup_read_all_with_cap(path: &[u8], first: u64) -> (u8, Vec<u8>) {
    #[cfg(test)]
    if let Some(answer) = READER.with(|r| r.borrow().as_ref().map(|r| r(path))) {
        return answer;
    }
    use std::io::Read;
    use std::os::unix::{ffi::OsStrExt, fs::OpenOptionsExt};
    if !cfg!(target_os = "linux") || path.is_empty() || path.contains(&0) {
        return (CG_ERROR, Vec::new());
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true).custom_flags(if cfg!(miri) {
        0
    } else {
        libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOFOLLOW
    });
    let file = match options.open(std::ffi::OsStr::from_bytes(path)) {
        Ok(f) => f,
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) => {
            return (CG_ABSENT, Vec::new());
        }
        Err(_) => return (CG_ERROR, Vec::new()),
    };
    let mut text = Vec::with_capacity(first as usize + 1);
    match file.take(CGROUP_READ_MAX + 1).read_to_end(&mut text) {
        Ok(n) if n as u64 <= CGROUP_READ_MAX => (CG_OK, text),
        _ => (CG_ERROR, Vec::new()),
    }
}
#[cfg(not(loom))]
pub use crate::threads::translated::system::over::{off_pool, on_pool, scope_places};

/// `std.tasks.scope_cancelled`: whether the scope of this thread is cancelled.
pub fn scope_cancelled() -> bool {
    cancel_scope_state() == CANCEL_SCOPE_CANCELLED
}
