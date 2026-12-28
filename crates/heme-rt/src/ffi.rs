//! `std.ffi`, and what std does with addresses.
//!
//! The functions with an address stay inside this crate. The translated code takes each address
//! from a live value right before it uses it.
use crate::raw::with_c_string;
use crate::{Bytes, Errno, OneOf2};
use std::ffi::{CStr, c_char};
use std::marker::PhantomData;

/// A descriptor, `std.os.Fd`. It never closes itself, and Blood's checks that it is closed once are
/// made before the translation. `BorrowedFd` only says that someone else closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fd {
    pub raw: i32,
}
pub type BorrowedFd = Fd;

/// `std.ffi.Ptr`: an address to read from.
#[derive(Clone, Copy, Debug)]
pub struct Ptr<T>(u64, PhantomData<T>);
impl<T> Ptr<T> {
    pub(crate) fn of(at: *const T) -> Self {
        Ptr(at.expose_provenance() as u64, PhantomData)
    }
    pub fn raw(self) -> u64 {
        self.0
    }
}
/// `std.ffi.MutPtr`: an address to write to.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only calls of Linux read it")
)]
pub struct MutPtr(pub(crate) u64);
impl MutPtr {
    // The translated calls name the type.
    #[allow(clippy::extra_unused_type_parameters)]
    pub(crate) fn from_raw<T>(addr: u64) -> Self {
        MutPtr(addr)
    }
}

/// `rt_slice_ptr` of `sys/fs/os.blood`.
pub(crate) fn flock_u64_mut_slice_ptr(words: &mut [u64]) -> u64 {
    words.as_mut_ptr().expose_provenance() as u64
}
/// `rt_slice_ptr` of `os/fd.blood`.
pub(crate) fn dents_buf_addr(buf: &mut [u8]) -> u64 {
    buf.as_mut_ptr().expose_provenance() as u64
}
/// `rt_load_u8` of `sys/fs/stat.blood`, which reads `errno` with it.
pub(crate) fn cwd_load_u8(base: u64, off: u64) -> u8 {
    let at = std::ptr::with_exposed_provenance::<u8>((base + off) as usize);
    // SAFETY: the caller passes the address of this thread's `errno` and an offset below 4.
    unsafe { at.read() }
}

/// The path of a call, `RawCPath` in `os/fd/cpath.blood`. Blood keeps an address. Here it is a
/// borrowed C string, so that the buffer cannot go away before the call.
#[derive(Clone, Copy, Debug)]
pub struct RawCPath<'a>(&'a CStr);
impl RawCPath<'_> {
    pub(crate) fn as_ptr(&self) -> *const c_char {
        self.0.as_ptr()
    }
}

/// Calls `f` with `rel` as a C string. A NUL inside is `EINVAL`.
pub(crate) fn with_cpath_bytes<E, R>(
    rel: &[u8],
    f: impl FnOnce(RawCPath) -> Result<R, E>,
) -> Result<R, OneOf2<E, Errno>> {
    let mut got = None;
    let called = with_c_string(rel, |p| {
        // SAFETY: `p` is a C string until the closure returns.
        got = Some(f(RawCPath(unsafe { CStr::from_ptr(p) })));
        Ok(())
    });
    called.map_err(OneOf2::B)?;
    got.expect("called").map_err(OneOf2::A)
}
/// `rel` with a NUL behind it. A NUL inside is `EINVAL`.
pub(crate) fn heap_cpath_buf(rel: &[u8]) -> Result<Bytes, Errno> {
    if rel.contains(&0) {
        return Err(Errno { code: libc::EINVAL });
    }
    let mut b = Bytes::with_capacity(rel.len() + 1);
    b.extend_from_slice(rel);
    b.push(0);
    Ok(b)
}
/// The C string of `len` bytes at `off`.
pub(crate) fn cpath_in_bytes(buf: &Bytes, off: u64, len: u64) -> Result<RawCPath<'_>, Errno> {
    let invalid = Errno { code: libc::EINVAL };
    let end = off.checked_add(len).and_then(|end| end.checked_add(1));
    let range = end.and_then(|end| buf.get(off as usize..end as usize));
    let c = range.and_then(|b| CStr::from_bytes_with_nul(b).ok());
    c.map(RawCPath).ok_or(invalid)
}

/// Which processor this is, `std.rt.host_cpu_word`: 1 for x86-64 and 2 for ARM64. Blood asks once
/// and keeps the answer. A Rust program knows it when it is compiled.
pub fn host_cpu_word() -> u64 {
    if cfg!(target_arch = "x86_64") {
        1
    } else if cfg!(target_arch = "aarch64") {
        2
    } else {
        0
    }
}
pub fn set_host_cpu_word(_word: u64) {}

/// Repeats `op` when a signal ended it.
pub fn retry_fdat_eintr<T>(mut op: impl FnMut() -> Result<T, Errno>) -> Result<T, Errno> {
    loop {
        match op() {
            Err(Errno { code: libc::EINTR }) => {}
            got => return got,
        }
    }
}

impl crate::Piece for Fd {
    fn size(&self) -> usize {
        0
    }
    fn put(&self, s: &mut crate::Str) {
        s.push_str(&format!("{self:?}"));
    }
}
/// `std.rt.cpu_count`: how many processors this process may use, asked once.
pub fn cpu_count() -> u64 {
    static CPUS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *CPUS.get_or_init(|| {
        affinity_cpus().unwrap_or_else(|| {
            // SAFETY: a question about the system without pointers.
            let online = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
            u64::try_from(online).unwrap_or(1).max(1)
        })
    })
}
/// The processors that Linux lets this process run on.
fn affinity_cpus() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let mut mask = [0u64; 16];
        // SAFETY: `mask` has the 128 bytes that are announced, and lives through the call.
        let rc =
            unsafe { libc::sched_getaffinity(0, size_of_val(&mask), mask.as_mut_ptr().cast()) };
        let n = mask.iter().map(|w| u64::from(w.count_ones())).sum();
        (rc == 0 && n > 0).then_some(n)
    }
    #[cfg(not(target_os = "linux"))]
    None
}

// `std.rt` on addresses, for the table of signals that `std.sys` keeps for the whole process. The
// table is never freed. The operations are those that the guard of the terminal has.
use crate::term_exit as te;
use std::sync::atomic::Ordering;

#[inline]
pub(crate) fn atomic_load_at<T: te::Word>(addr: u64, o: Ordering) -> T {
    te::atomic_load_at(addr, o)
}
#[inline]
pub(crate) fn atomic_store_at<T: te::Word>(addr: u64, v: T, o: Ordering) {
    te::atomic_store_at(addr, v, o);
}
#[inline]
pub(crate) fn atomic_swap_at<T: te::Word>(addr: u64, v: T, o: Ordering) -> T {
    te::atomic_swap_at(addr, v, o)
}
#[inline]
pub(crate) fn atomic_cas_at<T: te::Word>(
    addr: u64,
    from: T,
    to: T,
    ok: Ordering,
    no: Ordering,
) -> (T, bool) {
    te::atomic_cas_at(addr, from, to, ok, no)
}
/// The address of a word of `RtRoot`, which the process has once.
pub(crate) fn root_at(off: u64) -> u64 {
    te::rt_root_addr::<crate::term_exit::RtRoot>() + off
}
pub(crate) fn park_u32(addr: u64, expected: u32) {
    te::park_u32_raw(addr, expected);
}
pub(crate) fn wake_one_u32(addr: u64) {
    te::wake_one_u32_raw(addr);
}
pub(crate) fn wake_all_u32(addr: u64) {
    te::wake_all_u32_raw(addr);
}
/// `std.rt.pool_block_hint`: Blood calls it before each part of a long wait.
pub(crate) fn pool_block_hint() {
    crate::pool::block_hint();
}
/// `std.rt.pool_host_wait_slice_ns`: 0, a wait is not cut into slices. Blood does that while the
/// thread that rescues a pool without free threads is not running. This pool needs no rescue: a
/// place that is given away wakes or starts a thread at once.
pub(crate) fn pool_host_wait_slice_ns() -> u64 {
    te::pool_host_wait_slice_ns()
}
/// `std.rt.linux_sigaction_errno`: 0 or why the call failed.
pub(crate) fn linux_sigaction_errno(
    signal: i32,
    act: Option<crate::LinuxSigaction>,
    old: &mut crate::LinuxSigaction,
) -> i32 {
    te::linux_sigaction_errno(signal, act, old)
}
/// `bytes` bytes at a multiple of `align`, or 0. The start of the block is in the word before.
pub(crate) fn cell_alloc_aligned(bytes: u64, align: u64) -> u64 {
    let Some(size) = bytes.checked_add(align).and_then(|n| n.checked_add(8)) else {
        return 0;
    };
    let block = te::rt_alloc_host(size);
    if block == 0 || !align.is_power_of_two() {
        return 0;
    }
    // Blood counts it as an allocation of the heap, with the room for `align` if that is needed.
    crate::testing::note((if align <= 16 { bytes } else { size }) as usize);
    let cell = (block + 8 + (align - 1)) & !(align - 1);
    te::rt_store_u64(cell - 8, 0, block);
    cell
}
/// Gives back a cell that nothing uses any more.
pub(crate) fn cell_free_aligned(cell: u64, _align: u64) {
    if cell != 0 {
        te::rt_free_host(te::rt_load_u64(cell - 8, 0));
    }
}
/// `std.rt.linux_sigaction`: -1 when it fails, for a child between `fork` and `execve`.
pub(crate) fn linux_sigaction(
    signal: i32,
    act: Option<crate::LinuxSigaction>,
    old: &mut crate::LinuxSigaction,
) -> i32 {
    te::linux_sigaction_signal_safe(signal, act, old)
}
// The translated calls name the type.
#[allow(clippy::extra_unused_type_parameters)]
pub(crate) fn atomic_fetch_or_at<T>(addr: u64, v: u32, o: Ordering) -> u32 {
    let at = std::ptr::with_exposed_provenance_mut(addr as usize);
    // SAFETY: only for the cell of a poller, which is alive, aligned and only used atomically.
    unsafe { std::sync::atomic::AtomicU32::from_ptr(at) }.fetch_or(v, o)
}
pub(crate) fn atomic_fetch_sub_at<T: te::Word>(addr: u64, v: T, o: Ordering) -> T {
    te::atomic_fetch_sub_at(addr, v, o)
}
#[cfg(test)]
pub(crate) fn atomic_fetch_add_at<T: te::Word>(addr: u64, v: T, o: Ordering) -> T {
    te::atomic_fetch_add_at(addr, v, o)
}
/// The check of the order of locks that Blood does when it is asked for. There is none here.
#[cfg(test)]
pub(crate) fn lockdep_forbid_waker_under_lock(_kind: u32, _site: u64) {}
#[inline]
pub(crate) fn add_sat_u64(a: u64, b: u64) -> u64 {
    a.saturating_add(b)
}

// ---- cancellation ----

/// `std.rt.cancel_scope_state`: 0 outside of all scopes of tasks, 1 in one, 2 when it is cancelled.
pub(crate) fn cancel_scope_state() -> u8 {
    crate::tasks::scope_state()
}
pub(crate) use crate::pool::{
    cancel_poll_arm, cancel_poll_node, cancel_poll_trackable, cancel_wait_unregister,
};

/// The profile that Blood writes at the end when it is asked for one. There is none here.
pub(crate) fn profile_process_exit() {}

// ---- the environment and the arguments ----

/// The address of `s`, for a call that follows at once.
pub(crate) fn env_u8_slice_ptr(s: &[u8]) -> u64 {
    s.as_ptr().expose_provenance() as u64
}
pub(crate) fn env_state_get(_slot: u8) -> u64 {
    0
}
/// Memory for the name of a variable of more than 255 bytes. Each thread has one block, which the
/// next name replaces, so the name is good for the one call that follows.
pub(crate) fn arena_alloc(_start: u64, bytes: u64, _align: u64, _oom: bool, _site: u64) -> u64 {
    thread_local! {
        static NAME: std::cell::RefCell<Vec<std::cell::Cell<u8>>> = const {
            std::cell::RefCell::new(Vec::new())
        };
    }
    NAME.with_borrow_mut(|name| {
        name.resize(bytes as usize, std::cell::Cell::new(0));
        name.as_ptr().expose_provenance() as u64
    })
}
pub(crate) fn env_store_u8(base: u64, off: u64, value: u8) {
    te::rt_store_u8(base, off, value);
}
fn c_string_at<'a>(addr: u64) -> &'a [u8] {
    let at = std::ptr::with_exposed_provenance(addr as usize);
    // SAFETY: only for an answer of `getenv` right after the call.
    unsafe { std::ffi::CStr::from_ptr(at) }.to_bytes()
}
/// A `c".."` of a program.
pub fn cstr_literal(c: &'static std::ffi::CStr) -> crate::CStr {
    use std::sync::atomic::Ordering::{AcqRel, Acquire};
    let addr = c.as_ptr().expose_provenance() as u64;
    let known = LITERALS.iter().any(|slot| {
        let was = slot.compare_exchange(0, addr, AcqRel, Acquire);
        was.map_or_else(|there| there == addr, |_| true)
    });
    assert!(known, "too many C strings in the program");
    crate::CStr::Raw(addr)
}
/// The addresses that `cstr_literal` gave out. A table, because the child of a `fork` asks for them.
static LITERALS: [std::sync::atomic::AtomicU64; 64] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 64];

/// A C string that is never freed, and the one made before it.
struct Kept {
    text: std::ffi::CString,
    next: Option<&'static Kept>,
}
static KEPT: std::sync::atomic::AtomicPtr<Kept> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

fn kept() -> Option<&'static Kept> {
    // SAFETY: the pointer is null or comes from `Box::leak`, and what it points to never changes.
    unsafe { KEPT.load(std::sync::atomic::Ordering::Acquire).as_ref() }
}
/// Whether `c` is a C string that stays until the process ends.
pub(crate) fn is_kept(c: crate::CStr) -> bool {
    let crate::CStr::Raw(addr) = c;
    let literal = |slot: &std::sync::atomic::AtomicU64| {
        slot.load(std::sync::atomic::Ordering::Acquire) == addr
    };
    addr != 0
        && (LITERALS.iter().any(literal)
            || std::iter::successors(kept(), |k| k.next)
                .any(|k| k.text.as_ptr().addr() as u64 == addr))
}
pub(crate) fn cstr_bytes(c: crate::CStr) -> Bytes {
    let crate::CStr::Raw(addr) = c;
    c_string_at(addr).to_vec()
}
/// The text at `addr`, or where it stops being UTF-8.
pub(crate) fn ffi_arena_cstr_to_str(addr: u64) -> Result<crate::Str, crate::Malformed> {
    crate::bytes_into_str(c_string_at(addr).to_vec())
}
pub(crate) fn arg0_bytes() -> Option<Bytes> {
    crate::entry::argument(0)
}
/// The `i`th argument after the name of the program.
pub(crate) fn arg_bytes_at(i: u64) -> Option<Bytes> {
    crate::entry::argument(usize::try_from(i).ok()?.checked_add(1)?)
}
/// The entries of the environment that have a name and a `=`.
pub(crate) fn env_live_entries_bytes() -> Vec<crate::EnvEntryBytes> {
    let split = |e: Vec<u8>| {
        let at = e.iter().position(|b| *b == b'=').filter(|at| *at > 0)?;
        let (key, value) = (e[..at].to_vec(), e[at + 1..].to_vec());
        Some(crate::EnvEntryBytes { key, value })
    };
    crate::entry::environ()
        .into_iter()
        .filter_map(split)
        .collect()
}
/// The value of the first entry with this name.
pub(crate) fn env_live_var_bytes(name: &str) -> Option<Bytes> {
    let valid = !name.is_empty() && !name.bytes().any(|b| b == 0 || b == b'=');
    let mut entries = env_live_entries_bytes().into_iter();
    entries
        .find(|e| valid && e.key == name.as_bytes())
        .map(|e| e.value)
}
/// The environment as it was at the first call.
#[cfg(test)]
fn env_snapshot() -> &'static [crate::EnvEntryBytes] {
    static FIRST: std::sync::OnceLock<Vec<crate::EnvEntryBytes>> = std::sync::OnceLock::new();
    FIRST.get_or_init(env_live_entries_bytes)
}
#[cfg(test)]
pub(crate) fn env_snapshot_entries_bytes() -> Vec<crate::EnvEntryBytes> {
    let copy = |e: &crate::EnvEntryBytes| crate::EnvEntryBytes {
        key: e.key.clone(),
        value: e.value.clone(),
    };
    env_snapshot().iter().map(copy).collect()
}
#[cfg(test)]
pub(crate) fn env_snapshot_var_bytes(name: &str) -> Option<Bytes> {
    let entry = env_snapshot().iter().find(|e| e.key == name.as_bytes());
    entry.map(|e| e.value.clone())
}
#[cfg(test)]
pub(crate) fn env_snapshot_var(name: &str) -> Option<crate::Str> {
    crate::bytes_into_str(env_snapshot_var_bytes(name)?).ok()
}
/// The `i`th entry of the environment as a text.
pub(crate) fn env_at(i: u64) -> Option<crate::Str> {
    let entry = crate::entry::environ_entry(usize::try_from(i).ok()?)?;
    Some(crate::Str::from(String::from_utf8_lossy(&entry).as_ref()))
}

// ---- the child between fork and execve ----

pub(crate) fn fork_load_u8(base: u64, off: u64) -> u8 {
    te::rt_load_u8(base, off)
}
pub(crate) fn fork_load_u64(base: u64, off: u64) -> u64 {
    te::rt_load_u64(base, off)
}
/// The address of the four bytes that go to the parent.
pub(crate) fn fork_errno_buf_addr(b: &crate::ForkErrnoBuf) -> u64 {
    std::ptr::from_ref(b).expose_provenance() as u64
}

pub(crate) fn fork_u8_slice_ptr(s: &[u8]) -> u64 {
    s.as_ptr().expose_provenance() as u64
}
/// The same for a buffer that a call fills.
pub(crate) fn fork_u8_slice_mut_ptr(s: &mut [u8]) -> u64 {
    s.as_mut_ptr().expose_provenance() as u64
}
pub(crate) fn fork_u64_slice_ptr(s: &[u64]) -> u64 {
    s.as_ptr().expose_provenance() as u64
}

// ---- what the system has ----

/// A word of `RtRoot` that `probe` fills once with a number that is not 0.
pub(crate) fn rt_root_u32_cached(off: u64, probe: &mut dyn FnMut() -> u32) -> u32 {
    let slot = root_at(off);
    let cached = atomic_load_at::<u32>(slot, Ordering::Acquire);
    if cached != 0 {
        return cached;
    }
    let val = probe();
    let (prev, won) = atomic_cas_at::<u32>(slot, 0, val, Ordering::AcqRel, Ordering::Acquire);
    if won { val } else { prev }
}
pub(crate) fn rt_linux_wait_mode_cached(probe: &mut dyn FnMut() -> u32) -> u32 {
    /// `ROOT_LINUX_WAIT_MODE`.
    const AT: u64 = 132;
    rt_root_u32_cached(AT, probe)
}
/// The address of a function of a loaded library, or 0.
pub(crate) fn rt_dlsym_optional(handle: u64, name: &str) -> u64 {
    crate::raw::sys::linux_chdir_sys::dlsym(handle, name)
}
/// The same in a library by its name, if the process has loaded it.
pub(crate) fn rt_linux_lib_symbol(library: &str, name: &str) -> Option<u64> {
    if cfg!(not(target_os = "linux")) {
        return None;
    }
    let library = std::ffi::CString::new(library).ok()?;
    // SAFETY: the name is a C string, and no library is loaded by this.
    let handle = unsafe { libc::dlopen(library.as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD) };
    if handle.is_null() {
        return None;
    }
    let at = rt_dlsym_optional(handle.expose_provenance() as u64, name);
    // SAFETY: gives back the handle from above, once.
    unsafe { libc::dlclose(handle) };
    Some(at)
}

/// The address of `s`, for a call that follows at once.
pub(crate) fn physical_path_slice_ptr(s: &mut [u8]) -> u64 {
    s.as_mut_ptr().expose_provenance() as u64
}
/// What marks a text that stands for other bytes, at its end. It is different in every process, so
/// no word from outside ends with it.
fn os_mark() -> &'static str {
    use std::hash::{BuildHasher, RandomState};
    static MARK: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MARK.get_or_init(|| {
        let part = || RandomState::new().hash_one(0u8);
        format!("\u{10ffff}{:016x}{:016x}", part(), part())
    })
}
/// A word of a command line or an environment as a text. Blood puts the bytes into a `str` as they
/// are, which must be UTF-8 here. A word that is not becomes a character for each of its bytes, and
/// a mark. Only a byte below 128 is still that byte, so `/`, `=` and NUL are found as before.
pub(crate) fn os_word(word: &[u8]) -> crate::Str {
    match std::str::from_utf8(word) {
        Ok(text) => text.into(),
        Err(_) => {
            let mut text: String = word.iter().map(|b| char::from(*b)).collect();
            text.push_str(os_mark());
            text.as_str().into()
        }
    }
}
/// The bytes of a word that may come from [`os_word`].
pub(crate) fn os_bytes(word: &str) -> std::borrow::Cow<'_, [u8]> {
    match word.strip_suffix(os_mark()) {
        Some(text) => text.chars().map(|c| c as u8).collect(),
        None => word.as_bytes().into(),
    }
}
/// The same as a text to show, with a replacement for what is not UTF-8.
pub(crate) fn os_shown(word: &str) -> crate::Str {
    match os_bytes(word) {
        std::borrow::Cow::Borrowed(_) => word.into(),
        std::borrow::Cow::Owned(bytes) => crate::text::from_utf8_lossy(&bytes),
    }
}

/// A number that no other thread of the process has while this one runs.
#[cfg(test)]
pub(crate) fn sig_raw_tid() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    thread_local! {
        static MINE: u64 = NEXT.fetch_add(1, Ordering::Relaxed);
    }
    MINE.with(|n| *n)
}
/// Which sanitizers of Blood's runtime are on. There are none here.
#[cfg(test)]
pub(crate) fn rt_sanitize_flags() -> u64 {
    0
}

// ---- blocking calls ----

thread_local! {
    /// Odd while this thread has given its place in the pool away, and even otherwise.
    static BLOCKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// `std.rt.BlockKind`: what a thread is about to wait for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Readiness,
    ContendedMutex,
    Syscall,
}
/// Blood numbers the threads of its pool. Here they have no numbers, so this is one that no pool has.
const NO_SLOT: u64 = u64::MAX;

/// `std.rt.enter_blocking`: a task that is about to wait in the system lets another one run.
pub(crate) fn enter_blocking(_kind: BlockKind) -> crate::BlockToken {
    if !crate::pool::enter_blocking() {
        return block_token_none();
    }
    let now = BLOCKED.get() + 1;
    BLOCKED.set(now);
    crate::BlockToken {
        page_id: 1,
        slot: NO_SLOT,
        gen_: now,
    }
}
/// Waits for a place again, if `token` says that one was given away.
pub(crate) fn exit_blocking(token: crate::BlockToken) {
    if block_token_held(token) {
        crate::pool::exit_blocking(true);
        BLOCKED.set(BLOCKED.get() + 1);
    }
}
pub(crate) fn block_token_none() -> crate::BlockToken {
    crate::BlockToken {
        page_id: 0,
        slot: 0,
        gen_: 0,
    }
}
pub(crate) fn block_token_held(token: crate::BlockToken) -> bool {
    token.slot != 0 && token.gen_ & 1 == 1
}
#[cfg(test)]
pub(crate) fn pool_width() -> u64 {
    crate::pool::width()
}
/// Blood can run tasks as fibers of one thread. Here each has a thread.
#[cfg(test)]
pub(crate) fn fibers_active() -> bool {
    false
}
/// A C string that stays until the process ends. Blood keeps it in the arena of the block.
pub(crate) fn ffi_cstr_arena_bytes(bytes: &[u8]) -> u64 {
    use std::sync::atomic::Ordering::{AcqRel, Acquire};
    let text = std::ffi::CString::new(bytes).expect("no NUL");
    let addr = text.as_ptr().expose_provenance() as u64;
    let node = Box::leak(Box::new(Kept { text, next: None }));
    loop {
        node.next = kept();
        let was = node
            .next
            .map_or(std::ptr::null_mut(), |k| std::ptr::from_ref(k).cast_mut());
        let new = std::ptr::from_mut(node);
        if KEPT.compare_exchange(was, new, AcqRel, Acquire).is_ok() {
            return addr;
        }
    }
}
pub(crate) fn ffi_cstr_arena(s: &str) -> u64 {
    ffi_cstr_arena_bytes(s.as_bytes())
}
/// Two bits at `shift` of the word at `addr` that remember what `probe` said: 1 or 2.
pub(crate) fn rt_linux_syscall_gate_cached_at(
    addr: u64,
    shift: u32,
    mut probe: impl FnMut() -> u32,
) -> u32 {
    let mut seen = atomic_load_at::<u32>(addr, Ordering::Acquire);
    let known = seen >> shift & 3;
    if known != 0 {
        return known;
    }
    let tag = probe();
    if tag != 1 && tag != 2 {
        return 0;
    }
    loop {
        let known = seen >> shift & 3;
        if known != 0 {
            return known;
        }
        let next = seen | tag << shift;
        match atomic_cas_at(addr, seen, next, Ordering::AcqRel, Ordering::Acquire) {
            (_, true) => return tag,
            (now, false) => seen = now,
        }
    }
}
/// The C string at the start of `bytes`.
pub(crate) fn stack_cpath(bytes: &[u8]) -> RawCPath<'_> {
    RawCPath(CStr::from_bytes_until_nul(bytes).expect("a NUL in the buffer"))
}

/// `std.rt.ffi_arena_cstr_ptr`. Blood checks here that the arena of the copy is still there.
pub(crate) fn ffi_arena_cstr_ptr(addr: u64) -> u64 {
    addr
}

/// How many counters of this process are open, `PERF_SELF_FDS_CAP` at most.
static PERF_SELF_FDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
const PERF_SELF_FDS_CAP: u32 = 16;
/// `std.rt.perf_self_fd_try_acquire` (perf.blood).
pub(crate) fn perf_self_fd_try_acquire(want: u32) -> bool {
    use std::sync::atomic::Ordering::{AcqRel, Acquire};
    if want == 0 {
        return true;
    }
    let mut now = PERF_SELF_FDS.load(Acquire);
    loop {
        if want > PERF_SELF_FDS_CAP || now > PERF_SELF_FDS_CAP - want {
            return false;
        }
        match PERF_SELF_FDS.compare_exchange(now, now + want, AcqRel, Acquire) {
            Ok(_) => return true,
            Err(seen) => now = seen,
        }
    }
}
/// `std.rt.perf_self_fd_release` (perf.blood).
pub(crate) fn perf_self_fd_release(count: u32) {
    use std::sync::atomic::Ordering::{AcqRel, Acquire};
    let mut now = PERF_SELF_FDS.load(Acquire);
    while let Err(seen) =
        PERF_SELF_FDS.compare_exchange(now, now.saturating_sub(count), AcqRel, Acquire)
    {
        now = seen;
    }
}

// ---- std/rt/futex.blood: the budget of a timed wait whose clock may stand still ----

const WAIT_FALLBACK_INIT_NS: u64 = 100_000;
/// How often in a row a wait may come back at once with no progress of the clock before it owes a nap.
const WAIT_STALLED_RETRY_LIMIT: u32 = 64;

/// Starts a budget. `min_last_now` is a floor for the first reading, so that a clock that catches up does not
/// charge the inner wait as well. `u64::MAX`, or a clock that cannot be read, leaves only the sleeps to charge.
pub(crate) fn wait_budget_start(timeout_ns: u64, now: u64, min_last_now: u64) -> crate::WaitBudget {
    let last_now = if now == 0 && min_last_now == 0 {
        u64::MAX
    } else {
        now.max(min_last_now)
    };
    crate::WaitBudget {
        rem: timeout_ns,
        last_now,
        stalled_retries: 0,
    }
}
/// Charges one step that ended at `now`: the time that passed, or `slept_ns` if the clock did not move forward.
pub(crate) fn wait_budget_charge(
    b: crate::WaitBudget,
    now: u64,
    slept_ns: u64,
) -> crate::WaitBudget {
    if now > b.last_now {
        return crate::WaitBudget {
            rem: b.rem.saturating_sub(now - b.last_now),
            last_now: now,
            stalled_retries: 0,
        };
    }
    let charge = slept_ns.min(b.rem);
    let stalled_retries = if charge != 0 {
        0
    } else {
        (b.stalled_retries + 1).min(WAIT_STALLED_RETRY_LIMIT)
    };
    crate::WaitBudget {
        rem: b.rem - charge,
        last_now: b.last_now.saturating_add(charge),
        stalled_retries,
    }
}
/// The nap that is owed before the next wait, or 0.
pub(crate) fn wait_stalled_nap_ns(b: crate::WaitBudget) -> u64 {
    if b.stalled_retries < WAIT_STALLED_RETRY_LIMIT {
        0
    } else {
        b.rem.min(WAIT_FALLBACK_INIT_NS)
    }
}
/// The address of an atomic word, for the waits that take one.
pub(crate) fn atomic_addr(word: &crate::Atomic<u32>) -> u64 {
    std::ptr::from_ref(word).expose_provenance() as u64
}
/// `std.rt.park_u32_timeout`. Only the nap of `poll_budget_step` calls it, with a word that nobody else has: no wake
/// can come, so it is a sleep for `timeout_ns`. The caller charges the nap itself.
pub(crate) fn park_u32_timeout(addr: u64, expected: u32, timeout_ns: u64, _min_last_now: u64) {
    if te::atomic_load_at::<u32>(addr, Ordering::Acquire) == expected {
        std::thread::sleep(std::time::Duration::from_nanos(timeout_ns));
    }
}

// ---- the console of Windows, on other systems ----

pub(crate) fn term_win_exit_arm(_: u64, _: u64, _: u32, _: u32, _: u32, _: u32) -> i32 {
    1
}
pub(crate) fn term_win_exit_disarm() -> i32 {
    0
}
pub(crate) fn term_win_exit_set_undo(_: &[u8]) -> i32 {
    3
}
#[cfg(test)]
pub(crate) fn win_tty_winsize(fd: i32) -> Result<crate::Winsize, crate::Errno> {
    te::win_tty_winsize(fd)
}

#[cfg(test)]
mod kept_tests {
    use super::*;

    #[test]
    fn only_c_strings_that_stay_are_kept() {
        let made = crate::CStr::Raw(ffi_cstr_arena("some/path"));
        let more = crate::CStr::Raw(ffi_cstr_arena("other"));
        assert!(is_kept(made) && is_kept(more));
        assert!(is_kept(cstr_literal(c"literal")) && is_kept(cstr_literal(c"literal")));
        let crate::CStr::Raw(addr) = made;
        assert!(!is_kept(crate::CStr::Raw(addr + 1)));
        assert!(!is_kept(crate::CStr::Raw(0)));
        let own = std::ffi::CString::new("own").unwrap();
        assert!(!is_kept(crate::CStr::Raw(own.as_ptr().addr() as u64)));
        let open = crate::host::os::libc::open_cstr;
        assert!(
            open(cstr_literal(c"/dev/null"), libc::O_RDONLY, 0).is_ok_and(|fd| {
                // SAFETY: the descriptor was just opened and nothing else uses it.
                unsafe { libc::close(fd) == 0 }
            })
        );
    }
}
