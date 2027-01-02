//! POSIX worker alternate stacks. Crash signal handlers and backtrace formatting
//! are separate from the `__blood_rt_thread_init` stack lifetime boundary.

use core::cell::Cell;
use core::ffi::{c_char, c_int, c_void};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const STACK_BYTES: usize = 65536;
#[cfg(target_os = "macos")]
const MAP_ANONYMOUS: c_int = 0x1000;
#[cfg(not(target_os = "macos"))]
const MAP_ANONYMOUS: c_int = 0x20;
#[cfg(target_os = "macos")]
const SS_DISABLE: c_int = 4;
#[cfg(not(target_os = "macos"))]
const SS_DISABLE: c_int = 2;

#[cfg(target_os = "macos")]
type Key = usize;
#[cfg(not(target_os = "macos"))]
type Key = u32;

#[repr(C)]
struct Stack {
    ptr: *mut c_void,
    #[cfg(target_os = "macos")]
    size: usize,
    flags: c_int,
    #[cfg(not(target_os = "macos"))]
    size: usize,
}

const _: () = assert!(core::mem::size_of::<Stack>() == 24);

unsafe extern "C" {
    fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        off: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    fn sigaltstack(new: *const Stack, old: *mut Stack) -> c_int;
    fn pthread_key_create(key: *mut Key, dtor: extern "C" fn(*mut c_void)) -> c_int;
    fn pthread_setspecific(key: Key, value: *const c_void) -> c_int;
    fn getenv(name: *const c_char) -> *const c_char;
    #[cfg(target_os = "macos")]
    fn issetugid() -> c_int;
    #[cfg(not(target_os = "macos"))]
    fn getauxval(key: core::ffi::c_ulong) -> core::ffi::c_ulong;
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static EXIT_KEY: OnceLock<Option<Key>> = OnceLock::new();
std::thread_local! {
    static READY: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn destroy(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    let disable = Stack {
        ptr: null_mut(),
        size: STACK_BYTES,
        flags: SS_DISABLE,
    };
    // SAFETY: The pthread destructor runs on the thread which registered this
    // stack. Darwin requires the nonzero size even on the disable request.
    if unsafe { sigaltstack(&disable, null_mut()) } == 0 {
        READY.with(|ready| ready.set(false));
        // SAFETY: This is the original, exclusively owned mapping and libc has
        // just stopped treating it as the active alternate stack.
        let _ = unsafe { munmap(ptr, STACK_BYTES) };
    }
}

fn exit_key() -> Option<Key> {
    *EXIT_KEY.get_or_init(|| {
        let mut key = 0;
        // SAFETY: The out word matches pthread_key_t on the selected target;
        // the static destructor has the C ABI and takes the mapping pointer.
        (unsafe { pthread_key_create(&mut key, destroy) } == 0).then_some(key)
    })
}

fn opted_out() -> bool {
    #[cfg(target_os = "macos")]
    // SAFETY: This input-free libc query reads the process's privilege state.
    let secure = unsafe { issetugid() } != 0;
    #[cfg(not(target_os = "macos"))]
    // SAFETY: 23 is the AT_SECURE process auxiliary-vector tag on this target.
    let secure = unsafe { getauxval(23) } != 0;
    if secure {
        return true;
    }
    // SAFETY: The name is NUL-terminated. Program startup runs before Blood
    // code or its threads can modify the environment. A first byte of '0'
    // guarantees a second byte exists (at least the NUL terminator).
    unsafe {
        let value = getenv(c"BLOOD_BACKTRACE".as_ptr());
        !value.is_null() && value.read() == b'0' as c_char && value.add(1).read() == 0
    }
}

/// Sample native startup policy before any Blood thread can enter.
pub(crate) fn init_program() {
    if opted_out() {
        return;
    }
    let _ = exit_key();
    ENABLED.store(true, Ordering::Release);
    init_worker();
}

/// The runtime's native Program worker operation. Installation is lazy and
/// idempotent, and a failed mapping or installation may be retried.
pub fn init_worker() {
    if !ENABLED.load(Ordering::Acquire) || READY.with(Cell::get) {
        return;
    }
    // SAFETY: This creates a fresh anonymous private mapping, readable and
    // writable, with no file descriptor or selected address.
    let ptr = unsafe { mmap(null_mut(), STACK_BYTES, 3, MAP_ANONYMOUS | 2, -1, 0) };
    if ptr.addr() == usize::MAX {
        return;
    }
    let stack = Stack {
        ptr,
        size: STACK_BYTES,
        flags: 0,
    };
    // SAFETY: The new mapping is valid for the stack extent. libc copies the
    // target-layout Stack fields rather than borrowing the stack_t descriptor.
    if unsafe { sigaltstack(&stack, null_mut()) } != 0 {
        // SAFETY: libc did not install the attempted stack; it is still ours.
        let _ = unsafe { munmap(ptr, STACK_BYTES) };
        return;
    }
    READY.with(|ready| ready.set(true));
    if let Some(key) = exit_key() {
        // SAFETY: The key belongs to our C destructor and stores this exact
        // mapping's pointer until this thread leaves.
        let _ = unsafe { pthread_setspecific(key, ptr) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr::null;

    #[test]
    fn worker_registers_a_distinct_alternate_stack_once() {
        // No process-wide signal dispositions are changed by stack setup.
        ENABLED.store(true, Ordering::Release);
        std::thread::spawn(|| {
            init_worker();
            let mut stack = Stack {
                ptr: null_mut(),
                size: 0,
                flags: SS_DISABLE,
            };
            // SAFETY: A null new descriptor queries the caller's stack, and
            // the old descriptor points to live writable Stack storage.
            assert_eq!(unsafe { sigaltstack(null(), &mut stack) }, 0);
            assert_eq!(stack.size, STACK_BYTES);
            assert!(!stack.ptr.is_null());
            assert_eq!(stack.flags & SS_DISABLE, 0);
            let first = stack.ptr;
            init_worker();
            // SAFETY: As above, the old descriptor is writable for this query.
            assert_eq!(unsafe { sigaltstack(null(), &mut stack) }, 0);
            assert_eq!(stack.ptr, first);
        })
        .join()
        .unwrap();
    }
}
