//! One native thread-exit callback for the lowered arena and buffer-cache cleanup.
use core::cell::Cell;
use core::ffi::c_void;

std::thread_local! {
    static CLEANUP: Cell<Option<fn()>> = const { Cell::new(None) };
}

extern "C" fn clean_thread(_: *mut c_void) {
    if let Some(cleanup) = CLEANUP.with(Cell::get) {
        cleanup();
    }
    // Darwin permits a later OS destructor to enter Blood and register again;
    // keep the mark set during the current callback to prevent recursion.
    #[cfg(target_os = "macos")]
    CLEANUP.with(|slot| slot.set(None));
}

#[cfg(target_os = "macos")]
mod host {
    use super::{CLEANUP, c_void, clean_thread};

    unsafe extern "C" {
        fn pthread_main_np() -> i32;
        fn _tlv_atexit(dtor: extern "C" fn(*mut c_void), data: *mut c_void);
    }

    pub fn attach(cleanup: fn()) {
        let first = CLEANUP.with(|mark| {
            if mark.get().is_some() {
                return false;
            }
            mark.set(Some(cleanup));
            true
        });
        if !first {
            return;
        }
        // SAFETY: This libc query takes no inputs and reports only the current thread's role.
        if unsafe { pthread_main_np() } != 0 {
            return;
        }
        // SAFETY: Blood's runtime owns this thread's cleanup, the thunk has C ABI, and its
        // referenced static TLS lives through Darwin's TLV destructor phase. No data is borrowed.
        unsafe { _tlv_atexit(clean_thread, core::ptr::null_mut()) };
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod host {
    use super::{CLEANUP, c_void, clean_thread};
    use core::sync::atomic::{AtomicU8, AtomicU32, Ordering};

    unsafe extern "C" {
        fn pthread_key_create(key: *mut u32, dtor: extern "C" fn(*mut c_void)) -> i32;
        fn pthread_setspecific(key: u32, data: *mut c_void) -> i32;
    }

    static STATUS: AtomicU8 = AtomicU8::new(0);
    static KEY: AtomicU32 = AtomicU32::new(0);

    pub fn attach(cleanup: fn()) {
        loop {
            if STATUS.load(Ordering::Acquire) == 2 {
                let key = KEY.load(Ordering::Relaxed);
                CLEANUP.with(|slot| slot.set(Some(cleanup)));
                // SAFETY: STATUS's acquire read publishes an allocated pthread key. BIR uses
                // a non-null registration token only; the callback never dereferences it.
                let _ = unsafe { pthread_setspecific(key, core::ptr::without_provenance_mut(1)) };
                return;
            }
            if STATUS
                .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                let mut key = 0;
                // SAFETY: This thread exclusively owns registration until STATUS is published.
                // The destination key is writable and the destructor is a static C-ABI thunk.
                if unsafe { pthread_key_create(&mut key, clean_thread) } != 0 {
                    STATUS.store(0, Ordering::Release);
                    return;
                }
                KEY.store(key, Ordering::Relaxed);
                STATUS.store(2, Ordering::Release);
            }
        }
    }
}

pub use host::attach;

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicU32, Ordering};

    static EXITS: AtomicU32 = AtomicU32::new(0);

    fn cleanup() {
        let address = crate::memory::cells::thread_address::<512, 16>();
        assert_eq!(crate::memory::load_u64(address, 496), 23);
        EXITS.fetch_add(1, Ordering::Relaxed);
    }

    #[test]
    fn repeated_attachment_runs_one_cleanup_after_join() {
        std::thread::spawn(|| {
            let address = crate::memory::cells::thread_address::<512, 16>();
            crate::memory::store_u64(address, 496, 23);
            super::attach(cleanup);
            super::attach(cleanup);
            assert_eq!(EXITS.load(Ordering::Relaxed), 0);
        })
        .join()
        .unwrap();
        assert_eq!(EXITS.load(Ordering::Relaxed), 1);
    }
}
