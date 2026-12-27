//! What the translated tests need: threads of the system, and Blood's root block and pool page. Written by hand.
use crate::term_exit::*;

pub fn root_at(off: u64) -> u64 {
    rt_root_addr::<()>() + off
}
pub fn rt_atomic_load_u64(base: u64, off: u64) -> u64 {
    atomic_load_at(base + off, Ordering::Acquire)
}
/// Blood can run its tests on fibers of one thread. Here they never do.
pub fn fibers_active() -> bool {
    false
}
pub fn thread_id() -> u64 {
    sys::pthread_self()
}
pub fn thread_ptr(addr: u64) -> u64 {
    addr
}
extern "C" fn wake_entry(st: *mut libc::c_void) -> *mut libc::c_void {
    super::host_tests::th_test_wake_pthread_entry(st.expose_provenance() as u64);
    std::ptr::null_mut()
}
extern "C" fn watch_entry_c(st: *mut libc::c_void) -> *mut libc::c_void {
    super::host_tests::th_test_watch_pthread_entry(st.expose_provenance() as u64);
    std::ptr::null_mut()
}
type Entry = extern "C" fn(*mut libc::c_void) -> *mut libc::c_void;
pub fn entry() -> CFn {
    CFn((wake_entry as Entry as *const ()).expose_provenance() as u64)
}
pub fn watch_entry() -> CFn {
    CFn((watch_entry_c as Entry as *const ()).expose_provenance() as u64)
}
pub fn create(tid: &mut u64, _attr: Option<u64>, entry: u64, arg: u64) -> i32 {
    // SAFETY: a pointer to a function of this type, from `entry` or `watch_entry`.
    let f = unsafe {
        std::mem::transmute::<*const (), Entry>(std::ptr::with_exposed_provenance(entry as usize))
    };
    let mut t = std::mem::MaybeUninit::<libc::pthread_t>::uninit();
    // SAFETY: `t` is written on success, and `arg` is a block that outlives the thread, which `join` waits for.
    let rc = unsafe {
        libc::pthread_create(
            t.as_mut_ptr(),
            std::ptr::null(),
            f,
            std::ptr::with_exposed_provenance_mut(arg as usize),
        )
    };
    if rc == 0 {
        // SAFETY: written by the call above.
        *tid = unsafe { t.assume_init() } as u64;
    }
    rc
}
pub fn join(tid: u64, _value: Option<u64>) -> i32 {
    // SAFETY: a thread of `create`, joined once.
    unsafe { libc::pthread_join(tid as libc::pthread_t, std::ptr::null_mut()) }
}
/// Runs the test `name` in a process whose pool has one token, and answers whether this is that process.
pub fn one_token(name: &str) -> bool {
    if std::env::var_os("BLOOD_THREADS").is_some_and(|v| v == "1") {
        assert_eq!(crate::pool::width(), 1);
        return true;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--nocapture", "--test-threads=1"])
        .env("BLOOD_THREADS", "1")
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && text.contains("1 passed"), "{text}");
    false
}
