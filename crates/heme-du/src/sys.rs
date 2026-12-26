//! The part of Blood's `std.sys` that bdu uses: `stat` fields, whole files and the standard streams.
use crate::OsPath;
use crate::os::{Errno, Fd};
#[cfg(not(test))]
use std::fs::File;
use std::fs::OpenOptions;
use std::io::Write;
#[cfg(not(test))]
use std::mem::ManuallyDrop;
use std::os::fd::AsRawFd;
#[cfg(not(test))]
use std::os::fd::FromRawFd;

pub use heme_walk::FileKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoKind {
    NotFound,
    Denied,
    IsDir,
    BrokenPipe,
    Other { code: i32 },
}

impl IoKind {
    fn of(code: i32) -> IoKind {
        match code {
            libc::ENOENT => IoKind::NotFound,
            libc::EACCES | libc::EPERM => IoKind::Denied,
            libc::EISDIR => IoKind::IsDir,
            libc::EPIPE => IoKind::BrokenPipe,
            code => IoKind::Other { code },
        }
    }
    pub fn message(self) -> String {
        let code = match self {
            IoKind::NotFound => libc::ENOENT,
            IoKind::Denied => libc::EACCES,
            IoKind::IsDir => libc::EISDIR,
            IoKind::BrokenPipe => libc::EPIPE,
            IoKind::Other { code } => code,
        };
        Errno { code }.message()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoError {
    pub kind: IoKind,
    pub path: String,
}
type Res<T> = Result<T, IoError>;

pub fn io_of(code: i32, path: &str) -> IoError {
    IoError {
        kind: IoKind::of(code),
        path: path.to_string(),
    }
}
impl IoError {
    /// The error with a name, unless it already says where it happened.
    pub fn with_path(self, label: &str) -> IoError {
        if !self.path.is_empty() {
            return self;
        }
        IoError {
            path: label.to_string(),
            ..self
        }
    }
}
impl From<std::io::Error> for IoError {
    fn from(e: std::io::Error) -> IoError {
        io_of(e.raw_os_error().unwrap_or(libc::EIO), "")
    }
}

/// `struct stat`.
#[derive(Clone, Copy, Debug)]
pub struct CStat(pub libc::stat);

pub fn zero_stat() -> CStat {
    // SAFETY: `stat` is plain data for which all-zero is valid.
    CStat(unsafe { std::mem::zeroed() })
}
#[inline]
pub fn stat_mode(st: &CStat) -> u16 {
    #[allow(clippy::unnecessary_cast, reason = "the type differs between systems")]
    let mode = st.0.st_mode as u16;
    mode
}
#[inline]
pub fn stat_size(st: &CStat) -> i64 {
    st.0.st_size
}
#[inline]
pub fn stat_blocks(st: &CStat) -> i64 {
    st.0.st_blocks
}
#[inline]
pub fn stat_dev(st: &CStat) -> usize {
    // macOS has a signed 32-bit number, which is not sign-extended.
    #[cfg(target_os = "macos")]
    let dev = st.0.st_dev as u32 as usize;
    #[cfg(not(target_os = "macos"))]
    let dev = st.0.st_dev as usize;
    dev
}
#[inline]
pub fn stat_ino(st: &CStat) -> usize {
    st.0.st_ino as usize
}
#[inline]
pub fn stat_nlink(st: &CStat) -> usize {
    st.0.st_nlink as usize
}
/// The modification time in whole seconds.
#[inline]
pub fn stat_mtime_sec(st: &CStat) -> i64 {
    st.0.st_mtime
}
/// The BSD file flags. Linux has none.
#[inline]
pub fn stat_flags(st: &CStat) -> u32 {
    #[cfg(target_os = "macos")]
    let flags = st.0.st_flags;
    #[cfg(not(target_os = "macos"))]
    let flags = {
        let _ = st;
        0
    };
    flags
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenHow {
    Read,
    /// For writing, created or emptied.
    Truncate,
}

/// One read of at most 64 KiB, so that a slow pipe is looked at as soon as it has something.
fn read_once(fd: &impl AsRawFd, into: &mut Vec<u8>) -> Res<usize> {
    heme_walk::os::read_some(fd, into, 1 << 16).map_err(|e| io_of(e.0, ""))
}

pub struct Fs;

impl Fs {
    pub fn open(path: &OsPath, how: OpenHow) -> Res<Fd> {
        let mut o = OpenOptions::new();
        match how {
            OpenHow::Read => o.read(true),
            OpenHow::Truncate => o.write(true).create(true).truncate(true),
        };
        o.open(path)
            .map(Fd)
            .map_err(|e| IoError::from(e).with_path(&path.display_safe()))
    }
    pub fn size(fd: &Fd) -> Res<usize> {
        Ok(fd.0.metadata()?.len() as usize)
    }
    /// Appends what one read returns, up to 64 KiB. Returns 0 at the end.
    pub fn read_some(fd: &Fd, into: &mut Vec<u8>) -> Res<usize> {
        read_once(&fd.0, into)
    }
    pub fn write_all(fd: &Fd, bytes: &[u8]) -> Res<()> {
        Ok((&fd.0).write_all(bytes)?)
    }
}

/// The standard streams as plain descriptors. The standard library's own handles report success
/// when a descriptor is closed.
pub struct Stdio;

#[cfg(not(test))]
fn standard(raw: i32) -> ManuallyDrop<File> {
    // SAFETY: the file is never dropped, so the descriptor stays open.
    ManuallyDrop::new(unsafe { File::from_raw_fd(raw) })
}

impl Stdio {
    pub fn write_out(bytes: &[u8]) -> Res<()> {
        #[cfg(test)]
        return capture::STREAMS.with_borrow_mut(|s| {
            if let Some(code) = s.fail {
                return Err(io_of(code, ""));
            }
            s.out.extend_from_slice(bytes);
            Ok(())
        });
        #[cfg(not(test))]
        standard(1)
            .write_all(bytes)
            .map_err(|e| IoError::from(e).with_path("<stdout>"))
    }
    pub fn read_in(into: &mut Vec<u8>) -> Res<usize> {
        #[cfg(test)]
        return capture::STREAMS.with_borrow_mut(|s| {
            let n = s.input.len().min(4096);
            into.extend(s.input.drain(..n));
            Ok(n)
        });
        #[cfg(not(test))]
        read_once(&*standard(0), into).map_err(|e| e.with_path("<stdin>"))
    }
    pub fn eprintln(s: &str) {
        let line = format!("{s}\n");
        #[cfg(test)]
        capture::STREAMS.with_borrow_mut(|s| s.err.extend_from_slice(line.as_bytes()));
        // Nothing useful is left to do when standard error fails.
        #[cfg(not(test))]
        let _ = standard(2).write_all(line.as_bytes());
    }
    pub fn is_tty(fd: i32) -> bool {
        #[cfg(test)]
        return capture::STREAMS.with_borrow(|s| s.tty.get(fd as usize) == Some(&true));
        #[cfg(not(test))]
        // SAFETY: isatty only inspects the descriptor and fails for an invalid one.
        unsafe {
            libc::isatty(fd) == 1
        }
    }
}

/// Stand-ins for the standard streams of one test thread.
#[cfg(test)]
#[allow(clippy::items_after_test_module)]
pub mod capture {
    use std::cell::RefCell;

    pub struct Streams {
        pub input: Vec<u8>,
        pub out: Vec<u8>,
        pub err: Vec<u8>,
        /// Which of the descriptors 0 to 2 claim to be a terminal.
        pub tty: [bool; 3],
        /// The error of every write to standard output.
        pub fail: Option<i32>,
        /// The offset of the local time zone in seconds, instead of the real one.
        pub zone: Option<i64>,
    }
    thread_local!(pub static STREAMS: RefCell<Streams> = const { RefCell::new(Streams {
        input: vec![],
        out: vec![],
        err: vec![],
        tty: [false; 3],
        fail: None,
        zone: None,
    }) });
}

/// Year, month, day, hour and minute.
type Minute = (i64, i64, i64, i64, i64);

/// `sec` in the local time zone.
pub fn local_minute(sec: i64) -> Option<Minute> {
    #[cfg(test)]
    if let Some(offset) = capture::STREAMS.with_borrow(|s| s.zone) {
        return Some(utc_minute(sec + offset));
    }
    // SAFETY: `tm` is plain data for which all-zero is valid.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are to live values, and `localtime_r` only writes to `tm`.
    let done = unsafe { !libc::localtime_r(&sec, &mut tm).is_null() };
    done.then(|| {
        (
            i64::from(tm.tm_year) + 1900,
            i64::from(tm.tm_mon) + 1,
            i64::from(tm.tm_mday),
            i64::from(tm.tm_hour),
            i64::from(tm.tm_min),
        )
    })
}

/// `sec` in UTC. Days that the calendar of Blood does not reach stop at its ends.
pub fn utc_minute(sec: i64) -> Minute {
    const DAY: i64 = 86_400;
    let days = sec.div_euclid(DAY).clamp(-784_353_015_833, 784_351_576_776);
    let rem = sec.rem_euclid(DAY);
    // Days since 0000-03-01, in eras of 400 years. A year that starts in March ends with the leap day.
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        year,
        month,
        doy - (153 * mp + 2) / 5 + 1,
        rem / 3600,
        rem % 3600 / 60,
    )
}

/// Keeps SIGPIPE ignored while hdu runs, so that a closed pipe shows up as `EPIPE`.
#[derive(Debug)]
pub struct SigpipeGuard {
    inherited: libc::sighandler_t,
}
impl SigpipeGuard {
    pub fn ignore() -> SigpipeGuard {
        // SAFETY: SIG_IGN is a valid disposition for SIGPIPE.
        let inherited = unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
        SigpipeGuard { inherited }
    }
    /// Dies from SIGPIPE as a program without a handler would, unless the parent ignored it.
    pub fn reraise(self) {
        if self.inherited == libc::SIG_DFL {
            // SAFETY: restoring the default action and raising the signal ends the process.
            unsafe {
                libc::signal(libc::SIGPIPE, libc::SIG_DFL);
                libc::raise(libc::SIGPIPE);
            }
        }
    }
}
