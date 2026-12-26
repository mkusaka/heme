//! The operating system's process table, user names, and signals.
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;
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

/// Sends `sig` to `pid`, but only while the process that started at `start` still has that pid.
/// `Ok(false)` means that it is gone and nothing was sent.
pub fn signal(pid: u32, start: crate::procs::Start, sig: libc::c_int) -> Result<bool, i32> {
    // 0 and negative values would address whole process groups.
    let Some(target) = i32::try_from(pid).ok().filter(|p| *p > 0) else {
        return Err(if pid == 0 { libc::EPERM } else { libc::ESRCH });
    };
    if start_time(pid) != Some(start) {
        return Ok(false);
    }
    // SAFETY: kill has no memory effects, and `target` is one positive pid.
    if unsafe { libc::kill(target, sig) } == 0 {
        Ok(true)
    } else {
        Err(errno())
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_listed_and_described() {
        let pid = std::process::id();
        let r = read(true).unwrap();
        let me = r.procs.iter().find(|p| p.pid == pid).unwrap();
        assert_eq!(Some(me.start), start_time(pid));
        assert!(me.rss > 0 && me.threads > 0 && !me.args.is_empty());
        assert!(r.mem_total > me.rss && r.ncpu > 0);
        let d = detail(pid);
        let cwd = std::env::current_dir().unwrap();
        assert_eq!(d.cwd.as_deref(), cwd.to_str());
        assert!(d.fds.unwrap() > 0 && d.exe.is_some());
    }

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
    fn signals_need_the_right_start_time() {
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let start = start_time(child.id()).unwrap();
        assert_eq!(
            signal(child.id(), (start.0 - 1, start.1), libc::SIGKILL),
            Ok(false)
        );
        assert!(child.try_wait().unwrap().is_none());
        assert_eq!(signal(child.id(), start, libc::SIGKILL), Ok(true));
        child.wait().unwrap();
        assert_eq!(signal(0, start, libc::SIGTERM), Err(libc::EPERM));
    }
}
