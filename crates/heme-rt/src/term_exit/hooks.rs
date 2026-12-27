//! Ends of the process that Blood's compiler ties to this module: a trap calls `te_restore_abnormal_exit` before it
//! exits, and the handler of a crash calls `te_restore_abnormal_exit_async` before it raises the signal again. Here a trap
//! is a panic. Written by hand; `te_root_hooks` stands for Blood's function of this name, which only keeps the entry
//! points alive, and is called when the state is made.
use super::*;
use std::cell::UnsafeCell;
use std::sync::Once;
use std::sync::atomic::AtomicBool;

/// The signals that Blood's runtime takes for a crash.
const CRASHES: [i32; 6] = [
    libc::SIGSEGV,
    libc::SIGBUS,
    libc::SIGILL,
    libc::SIGFPE,
    libc::SIGTRAP,
    libc::SIGABRT,
];

struct Before(UnsafeCell<[Option<libc::sigaction>; 6]>);
// SAFETY: written once, before the handlers that read it are installed.
unsafe impl Sync for Before {}
static BEFORE: Before = Before(UnsafeCell::new([None; 6]));
static IN_CRASH: AtomicBool = AtomicBool::new(false);

extern "C" fn on_crash(sig: i32, info: *mut libc::siginfo_t, _: *mut libc::c_void) {
    if IN_CRASH.swap(true, Ordering::SeqCst) {
        sys::exit_now(sig + 128);
    }
    te_restore_abnormal_exit_async();
    // What was there before takes over: the default action, or the message of Rust about a stack overflow.
    for (i, &s) in CRASHES.iter().enumerate() {
        // SAFETY: `BEFORE` was filled before this handler was installed, and `sigaction` may be called here.
        unsafe {
            if let Some(old) = &(*BEFORE.0.get())[i] {
                libc::sigaction(s, old, std::ptr::null_mut());
            }
        }
    }
    IN_CRASH.store(false, Ordering::SeqCst);
    // Small codes are those of a fault, others those of `kill`. macOS gives such a code for `kill` as well, but no address.
    // SAFETY: the system passes the details of the signal.
    let fault = sig != libc::SIGTRAP
        && sig != libc::SIGABRT
        && unsafe { matches!((*info).si_code, 1..=15) && !(*info).si_addr().is_null() };
    if !fault {
        // Rust's handler would only return.
        te_sigaction_set(sig, SIG_DFL, 0, te_sigset_empty());
        // Blocked until this handler returns.
        sys::raise(sig);
    }
}

pub fn te_root_hooks() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let next = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            te_restore_abnormal_exit();
            next(info);
        }));
        for (i, &s) in CRASHES.iter().enumerate() {
            // SAFETY: the actions are complete, `on_crash` only does what a handler may do, and nothing reads
            // `BEFORE` until the handler for `s` is installed by the last call.
            unsafe {
                let mut old: libc::sigaction = std::mem::zeroed();
                if libc::sigaction(s, std::ptr::null(), &mut old) != 0
                    || old.sa_sigaction == libc::SIG_IGN
                {
                    continue;
                }
                (*BEFORE.0.get())[i] = Some(old);
                let mut act: libc::sigaction = std::mem::zeroed();
                act.sa_sigaction = on_crash as *const () as usize;
                act.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
                libc::sigfillset(&mut act.sa_mask);
                libc::sigaction(s, &act, std::ptr::null_mut());
            }
        }
    });
}
