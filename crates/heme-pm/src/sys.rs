//! The operating system's process table, user names, and signals.
// Its parsers and its walk over a directory like `/proc` are tested on every system.
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), expect(dead_code))]
#[path = "linux.rs"]
pub mod linux;
#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(target_os = "macos")]
#[path = "darwin.rs"]
mod imp;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod imp {
    use crate::procs::*;
    pub fn read(_: bool) -> Result<Reading, ReadError> {
        Err((libc::ENOSYS, "process table"))
    }
    pub fn start_time(_: u32) -> Option<Start> {
        None
    }
    pub fn detail(_: u32) -> Detail {
        Detail::default()
    }
}

pub use imp::{detail, read, start_time};

pub fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

pub fn strerror(code: i32) -> String {
    // SAFETY: strerror returns a NUL-terminated string that is copied before any other call.
    let s = unsafe { std::ffi::CStr::from_ptr(libc::strerror(code)) };
    s.to_string_lossy().into_owned()
}

pub fn unix_time() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.map_or(0, |d| d.as_secs() as i64)
}

/// Every user name that is known before it is asked for.
#[cfg(target_os = "linux")]
pub use linux::users;

#[cfg(not(target_os = "linux"))]
pub fn users() -> std::collections::HashMap<u32, String> {
    Default::default()
}

/// Blood reads `/etc/passwd` on Linux, so other sources of names do not count there.
#[cfg(target_os = "linux")]
pub fn user_name(_: u32) -> Option<String> {
    None
}

#[cfg(not(target_os = "linux"))]
pub fn user_name(uid: u32) -> Option<String> {
    // Blood reads macOS's `nobody` (-2) as a number that has no name.
    if cfg!(target_os = "macos") && i32::try_from(uid).is_err() {
        return None;
    }
    let mut buf = vec![0u8; 16 * 1024];
    let mut found = std::ptr::null_mut();
    // SAFETY: every pointer refers to a live local, `buf` is passed with its length, and the
    // name points into `buf`, which outlives the copy.
    unsafe {
        let mut pw: libc::passwd = std::mem::zeroed();
        let r = libc::getpwuid_r(uid, &mut pw, buf.as_mut_ptr().cast(), buf.len(), &mut found);
        if r != 0 || found.is_null() {
            return None;
        }
        let name = std::ffi::CStr::from_ptr(pw.pw_name);
        Some(name.to_string_lossy().into_owned())
    }
}

/// Sends `sig` to one process. Returns an errno.
pub fn signal(pid: u32, sig: libc::c_int) -> Result<(), i32> {
    // 0 and negative values would address whole process groups.
    let Some(target) = i32::try_from(pid).ok().filter(|p| *p > 0) else {
        return Err(if pid == 0 { libc::EPERM } else { libc::ESRCH });
    };
    // SAFETY: kill has no memory effects, and `target` is one positive pid.
    match unsafe { libc::kill(target, sig) } {
        0 => Ok(()),
        _ => Err(errno()),
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn a_listening_socket_is_found() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let d = detail(std::process::id());
        assert!(
            d.listening
                .iter()
                .any(|s| s.proto == "tcp" && s.addr == addr)
        );
    }

    #[test]
    fn process_groups_cannot_be_signalled() {
        assert_eq!(signal(0, libc::SIGTERM), Err(libc::EPERM));
        assert_eq!(signal(u32::MAX, libc::SIGTERM), Err(libc::ESRCH));
    }
}
