//! The part of Blood's `std.sys` that bgrep uses: files, processes, environment, `stat` fields.
#[cfg(test)]
use crate::os::Fd;
use crate::os::{self, Errno, Timespec};
use std::ffi::CStr;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

pub use heme_walk::FileKind;
#[cfg(test)]
pub use testing::*;

#[cfg(test)]
mod testing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoKind {
    NotFound,
    Denied,
    Exists,
    NotDir,
    IsDir,
    Invalid,
    Other { code: i32 },
}

/// The system's text for the error.
impl std::fmt::Display for IoKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let code = match *self {
            IoKind::NotFound => libc::ENOENT,
            IoKind::Denied => libc::EACCES,
            IoKind::Exists => libc::EEXIST,
            IoKind::NotDir => libc::ENOTDIR,
            IoKind::IsDir => libc::EISDIR,
            IoKind::Invalid => libc::EINVAL,
            IoKind::Other { code } => code,
        };
        f.write_str(&Errno { code }.message())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoError {
    pub kind: IoKind,
    pub path: String,
}
type Res<T> = Result<T, IoError>;

pub fn io(kind: IoKind, path: &str) -> IoError {
    IoError {
        kind,
        path: path.to_string(),
    }
}
fn fault(path: &str) -> impl Fn(std::io::Error) -> IoError + '_ {
    move |e| {
        let code = e.raw_os_error().unwrap_or(libc::EIO);
        let kind = match code {
            libc::ENOENT => IoKind::NotFound,
            libc::EACCES | libc::EPERM => IoKind::Denied,
            libc::EEXIST => IoKind::Exists,
            libc::ENOTDIR => IoKind::NotDir,
            libc::EISDIR => IoKind::IsDir,
            libc::EINVAL => IoKind::Invalid,
            code => IoKind::Other { code },
        };
        io(kind, path)
    }
}

/// What `fstat` says about a file.
#[derive(Clone, Copy)]
pub struct CStat(libc::stat);

impl CStat {
    pub fn of_fd(raw: i32) -> Result<CStat, Errno> {
        let mut st = zero_stat();
        // SAFETY: `st` is a valid destination; a bad descriptor only makes the call fail.
        match unsafe { libc::fstat(raw, &mut st.0) } {
            0 => Ok(st),
            _ => Err(std::io::Error::last_os_error().into()),
        }
    }
    pub fn at(dir: i32, path: &CStr, flags: i32) -> Result<CStat, Errno> {
        let mut st = zero_stat();
        // SAFETY: `path` is NUL-terminated and `st` is a valid destination.
        match unsafe { libc::fstatat(dir, path.as_ptr(), &mut st.0, flags) } {
            0 => Ok(st),
            _ => Err(std::io::Error::last_os_error().into()),
        }
    }
    pub fn is_regular(&self) -> bool {
        stat_mode(*self) & 0xF000 == 0x8000
    }
    pub fn size(&self) -> i64 {
        self.0.st_size as i64
    }
}

pub fn zero_stat() -> CStat {
    // SAFETY: `stat` is plain old data, for which all zeros is a valid value.
    CStat(unsafe { std::mem::zeroed() })
}
pub fn stat_mode(st: CStat) -> u16 {
    st.0.st_mode as u16
}
pub fn stat_size(st: CStat) -> i64 {
    st.size()
}
pub fn stat_dev(st: CStat) -> usize {
    st.0.st_dev as usize
}
pub fn stat_ino(st: CStat) -> usize {
    st.0.st_ino as usize
}
pub fn stat_mtime(st: CStat) -> Timespec {
    Timespec {
        sec: st.0.st_mtime as i64,
        nsec: st.0.st_mtime_nsec as i64,
    }
}
pub fn stat_atime(st: CStat) -> Timespec {
    Timespec {
        sec: st.0.st_atime as i64,
        nsec: st.0.st_atime_nsec as i64,
    }
}
pub fn stat_ctime(st: CStat) -> Timespec {
    Timespec {
        sec: st.0.st_ctime as i64,
        nsec: st.0.st_ctime_nsec as i64,
    }
}
/// When the file was created, where the system records it in `stat`.
pub fn stat_birth(st: CStat) -> Option<Timespec> {
    #[cfg(target_os = "macos")]
    return Some(Timespec {
        sec: st.0.st_birthtime as i64,
        nsec: st.0.st_birthtime_nsec as i64,
    });
    #[cfg(not(target_os = "macos"))]
    {
        let _ = st;
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub kind: FileKind,
    pub hidden: bool,
}

/// The file system by path.
pub struct Fs;

impl Fs {
    pub fn read_into(path: &str, into: &mut Vec<u8>) -> Res<()> {
        let mut read = |p| std::fs::File::open(p)?.read_to_end(into);
        read(path).map(drop).map_err(fault(path))
    }
    pub fn write(path: &str, bytes: &[u8]) -> Res<()> {
        std::fs::write(path, bytes).map_err(fault(path))
    }
    pub fn list(dir: &str) -> Res<Vec<DirEntry>> {
        let read = || {
            let mut out = vec![];
            for e in std::fs::read_dir(dir)? {
                let e = e?;
                let t = e.file_type()?;
                let name = e.file_name().to_string_lossy().into_owned();
                out.push(DirEntry {
                    hidden: name.starts_with('.'),
                    name,
                    kind: if t.is_dir() {
                        FileKind::Dir
                    } else if t.is_file() {
                        FileKind::File
                    } else if t.is_symlink() {
                        FileKind::Symlink
                    } else {
                        FileKind::Other
                    },
                });
            }
            out.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(out)
        };
        read().map_err(fault(dir))
    }
    /// The canonical form of `path`.
    pub fn resolve(path: &str) -> Res<String> {
        let p = std::fs::canonicalize(path).map_err(fault(path))?;
        p.into_os_string()
            .into_string()
            .map_err(|_| io(IoKind::Invalid, path))
    }
    pub fn remove(path: &str) -> Res<()> {
        std::fs::remove_file(path).map_err(fault(path))
    }
    pub fn remove_tree(path: &str) -> Res<()> {
        std::fs::remove_dir_all(path).map_err(fault(path))
    }
}

pub fn cwd() -> Res<String> {
    let p = std::env::current_dir().map_err(fault("."))?;
    p.into_os_string()
        .into_string()
        .map_err(|_| io(IoKind::Invalid, "."))
}

pub struct Env;

impl Env {
    pub fn var(name: &str) -> Option<String> {
        #[cfg(test)]
        if let Some(found) = test_env_var(name) {
            return found;
        }
        let os = std::env::var_os(name).or_else(|| {
            // The names that Blood's bgrep reads work too.
            std::env::var_os(format!("BGREP_{}", name.strip_prefix("HGREP_")?))
        });
        os.map(|v| v.to_string_lossy().into_owned())
    }
}

pub struct Stdio;

impl Stdio {
    pub fn eprintln(s: &str) {
        #[cfg(test)]
        StdioCapture::with(|b| {
            b.extend_from_slice(s.as_bytes());
            b.push(b'\n');
        });
        // Nothing useful is left to do when standard error fails.
        let _ = writeln!(std::io::stderr().lock(), "{s}");
    }
    pub fn is_tty(fd: i32) -> bool {
        #[cfg(test)]
        if let Some(tty) = TEST_TTY.get() {
            return tty && fd == 1;
        }
        // SAFETY: isatty only inspects the descriptor and fails for an invalid one.
        unsafe { libc::isatty(fd) == 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Never,
    Always,
    Auto,
}
impl ColorMode {
    pub fn parse(text: &str) -> Result<ColorMode, crate::Malformed> {
        match text {
            "never" => Ok(ColorMode::Never),
            "always" => Ok(ColorMode::Always),
            "auto" => Ok(ColorMode::Auto),
            _ => Err(crate::Malformed { at: 0 }),
        }
    }
}
/// Windows consoles need a mode switch for colors; other terminals do not.
pub fn enable_vt_if_console(_fd: i32) -> bool {
    true
}

pub fn close_raw(raw: i32) {
    drop(os::from_raw(raw));
}

/// Keeps SIGPIPE ignored while bgrep runs, so that a closed pipe shows up as `EPIPE`.
#[derive(Clone, Copy, Debug)]
pub struct SigpipeGuard {
    inherited_ignore: bool,
}
pub fn ignore_sigpipe_scoped() -> Result<SigpipeGuard, Errno> {
    // Rust's runtime already ignores the signal; what matters is what the parent had asked for.
    Ok(SigpipeGuard {
        inherited_ignore: INHERITED_IGNORE.load(Ordering::Relaxed),
    })
}
impl SigpipeGuard {
    pub fn restore(self) {
        if !self.inherited_ignore {
            // SAFETY: SIG_DFL is a valid disposition for SIGPIPE.
            unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
        }
    }
    /// Dies from SIGPIPE as a program without a handler would, unless the parent ignored it.
    pub fn reraise(self) {
        if !self.inherited_ignore {
            // SAFETY: restoring the default action and raising the signal ends the process.
            unsafe {
                libc::signal(libc::SIGPIPE, libc::SIG_DFL);
                libc::raise(libc::SIGPIPE);
            }
        }
    }
}

static INHERITED_IGNORE: AtomicBool = AtomicBool::new(false);
static STDOUT_CLOSED: AtomicBool = AtomicBool::new(false);

/// Whether the process started without a standard output. Rust's runtime opens `/dev/null` in its
/// place, which would hide the write error.
pub fn stdout_was_closed() -> bool {
    STDOUT_CLOSED.load(Ordering::Relaxed)
}

/// Runs before `main`, while the inherited SIGPIPE disposition and descriptors are still visible.
extern "C" fn note_inherited_state() {
    // SAFETY: both calls only read: a null new action and F_GETFD change nothing.
    let (ignored, closed) = unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        let read = libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut old) == 0;
        (
            read && old.sa_sigaction == libc::SIG_IGN,
            libc::fcntl(1, libc::F_GETFD) == -1,
        )
    };
    INHERITED_IGNORE.store(ignored, Ordering::Relaxed);
    STDOUT_CLOSED.store(closed, Ordering::Relaxed);
}

#[used]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
#[cfg_attr(not(target_vendor = "apple"), unsafe(link_section = ".init_array"))]
static NOTE_INHERITED_STATE: extern "C" fn() = note_inherited_state;

/// Ends the child `pid` at once.
pub fn kill(pid: i32) {
    // SAFETY: `pid` is a child that has not been waited for, so its number is not reused yet.
    unsafe { libc::kill(pid, libc::SIGKILL) };
}
/// Waits for the child `pid` and says whether it succeeded.
pub fn wait(pid: i32) -> bool {
    let mut status = 0;
    loop {
        // SAFETY: `status` is a valid destination and `pid` is a child of this process.
        match unsafe { libc::waitpid(pid, &mut status, 0) } {
            -1 if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) => {}
            -1 => return false,
            _ => return libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0,
        }
    }
}
