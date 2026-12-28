//! Files (`std.sys.Fs`) and standard output (`std.sys.Stdio`), through the services of `heme-rt`.

use heme_rt::OsPath;
use heme_rt::sys::{fs, stdio};
pub use heme_rt::{
    DirEntry, Fd, FileId, FileKind, FlockMode, IoError, IoKind, OpenHow, Stat, SyncMode,
};

/// The end of the longest file that the calls of the system can name (`std.os.MAX_FILE_LEN`).
pub const MAX_FILE_LEN: u64 = i64::MAX as u64;

fn os(path: &str) -> OsPath {
    OsPath::from_str(path)
}

pub fn io_error(kind: IoKind, path: &str) -> IoError {
    IoError {
        kind,
        path: path.into(),
    }
}

#[cfg(test)]
pub use fs::list;
pub use fs::{
    close, exists, lock, make_dir_all, open, read, read_at, remove, rename, stat, stat_fd, sync,
    temp_seed, truncate, write_all, write_at,
};
pub use stdio::write_out;

pub fn open_mode_os(path: &str, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
    fs::open_mode_os(&os(path), how, mode)
}
pub fn close_quiet(fd: Fd) {
    heme_rt::sys::close_quiet(fd);
}
pub fn stat_follow(path: &str) -> Result<Stat, IoError> {
    fs::stat_follow_os(&os(path))
}
pub fn sync_dir_os(dir: &str) -> Result<(), IoError> {
    fs::sync_dir_os(&os(dir))
}
pub fn link_os(from: &str, to: &str) -> Result<(), IoError> {
    fs::link_os(&os(from), &os(to))
}
pub fn temp_name(dir: &str, leaf: &str, pid: i32, n: u64) -> String {
    heme_rt::os::temp_name(dir, leaf, pid, n).to_string()
}
pub fn parent(path: &str) -> Option<&str> {
    heme_rt::path::parent_view_in(heme_rt::path::host_flavor(), path)
}

/// `std.sys.Fs.write`. The tests hand on slices.
#[cfg(test)]
pub fn write(path: &str, bytes: &[u8]) -> Result<(), IoError> {
    fs::write(path, &bytes.to_vec())
}
#[cfg(test)]
pub fn read_text(path: &str) -> Result<String, IoError> {
    String::from_utf8(read(path)?).map_err(|_| io_error(IoKind::Invalid, path))
}
#[cfg(test)]
pub fn symlink(target: &str, at: &str) -> Result<(), IoError> {
    heme_rt::os::symlink(target, at).map_err(|e| io_of(e.code, at))
}
/// The error that a call of the system failed with.
#[cfg(test)]
pub fn io_of(code: i32, path: &str) -> IoError {
    let kind = match code {
        libc::ENOENT => IoKind::NotFound,
        libc::EPERM => IoKind::NotPermitted,
        libc::EACCES => IoKind::Denied,
        libc::EEXIST => IoKind::Exists,
        libc::ENOTDIR => IoKind::NotDir,
        libc::EISDIR => IoKind::IsDir,
        libc::ENOTEMPTY => IoKind::NotEmpty,
        libc::EINVAL => IoKind::Invalid,
        libc::ETIMEDOUT => IoKind::TimedOut,
        libc::EPIPE => IoKind::BrokenPipe,
        libc::EAGAIN => IoKind::WouldBlock,
        _ => IoKind::Other(code),
    };
    io_error(kind, path)
}
