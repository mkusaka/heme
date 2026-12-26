//! Thin POSIX layer: raw descriptors, so a closed stdout is an error rather than ignored.
#[cfg(test)]
use crate::tests::world;
use std::ffi::{CStr, c_char, c_int};

pub const STDOUT: c_int = 1;
pub const STDERR: c_int = 2;

/// Copies `argv[1..]` as raw bytes and makes a closed pipe an `EPIPE` error instead of a signal.
///
/// # Safety
/// `argc` and `argv` must be the values the C runtime passed to `main`.
pub unsafe fn init(argc: c_int, argv: *const *const c_char) -> Vec<Vec<u8>> {
    // SAFETY: setting a signal disposition before any thread exists.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    (1..argc.max(1) as usize)
        // SAFETY: the caller promises `argc` valid NUL-terminated strings in `argv`.
        .map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_bytes().to_vec())
        .collect()
}

pub fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(0)
}

/// Writes all of `data`, or returns the errno of the failing `write`.
pub fn write_all(fd: c_int, mut data: &[u8]) -> Result<(), i32> {
    #[cfg(test)]
    if let Some(result) = world::write(fd, data) {
        return result;
    }
    while !data.is_empty() {
        // SAFETY: the pointer and length describe the live slice `data`.
        let n = unsafe { libc::write(fd, data.as_ptr().cast(), data.len()) };
        if n >= 0 {
            data = &data[n as usize..];
            continue;
        }
        match errno() {
            libc::EINTR => {}
            libc::EAGAIN => {
                let mut p = libc::pollfd {
                    fd,
                    events: libc::POLLOUT,
                    revents: 0,
                };
                // SAFETY: `p` is one valid pollfd.
                unsafe { libc::poll(&mut p, 1, -1) };
            }
            e => return Err(e),
        }
    }
    Ok(())
}

/// Best-effort diagnostics; a failed write to stderr is dropped.
pub fn warn(line: &[u8]) {
    let _ = write_all(STDERR, line);
}

/// The system's text for `errno`, without Rust's `(os error N)` suffix.
pub fn message(errno: i32) -> String {
    // SAFETY: strerror returns a NUL-terminated string valid until the next call; it is copied.
    unsafe { CStr::from_ptr(libc::strerror(errno)) }
        .to_string_lossy()
        .into_owned()
}

/// The most one call reads. macOS refuses more than `i32::MAX`.
const READ_MAX: usize = 1 << 30;

pub fn read(fd: c_int, buf: &mut [u8]) -> Result<usize, i32> {
    #[cfg(test)]
    if let Some(result) = world::read(fd, buf) {
        return result;
    }
    loop {
        // SAFETY: the pointer and length describe the writable slice `buf`.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len().min(READ_MAX)) };
        if n >= 0 {
            return Ok(n as usize);
        }
        match errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

pub fn fstat(fd: c_int) -> Result<libc::stat, i32> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `st` is writable; it is read only when fstat reports success.
    unsafe {
        if libc::fstat(fd, st.as_mut_ptr()) == 0 {
            #[cfg(test)]
            world::fstat(st.assume_init_mut());
            Ok(st.assume_init())
        } else {
            Err(errno())
        }
    }
}

/// `stat`, or `lstat` when not to `follow` a link.
pub fn stat(path: &[u8], follow: bool) -> Result<libc::stat, i32> {
    #[cfg(test)]
    world::before_stat(follow);
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    let get = if follow { libc::stat } else { libc::lstat };
    // SAFETY: `p` is NUL-terminated; `st` is read only when the call reports success.
    unsafe {
        if get(p.as_ptr(), st.as_mut_ptr()) == 0 {
            Ok(st.assume_init())
        } else {
            Err(errno())
        }
    }
}

pub fn open(path: &[u8], flags: c_int, mode: u32) -> Result<std::os::fd::OwnedFd, i32> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let p = std::ffi::CString::new(path).map_err(|_| libc::EINVAL)?;
    loop {
        // SAFETY: `p` is NUL-terminated and the mode is passed as open expects it.
        let fd = unsafe { libc::open(p.as_ptr(), flags | libc::O_CLOEXEC, mode as libc::c_uint) };
        if fd >= 0 {
            #[cfg(test)]
            world::opened(fd, flags);
            // SAFETY: open just returned this descriptor and nothing else owns it.
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        match errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

/// What `fsync`, `fchmod` and `close` report.
fn status(code: c_int) -> Result<(), i32> {
    if code == 0 { Ok(()) } else { Err(errno()) }
}

/// Flushes to the disk itself, which plain `fsync` does not do on macOS.
pub fn sync(fd: c_int) -> Result<(), i32> {
    #[cfg(target_os = "macos")]
    // SAFETY: F_FULLFSYNC takes no argument and only affects the descriptor.
    if unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) } == 0 {
        return Ok(());
    }
    // SAFETY: fsync only affects the descriptor.
    match status(unsafe { libc::fsync(fd) }) {
        // Some file systems cannot flush a directory.
        Err(libc::EINVAL | libc::ENOTSUP) => Ok(()),
        other => other,
    }
}

pub fn chmod(fd: c_int, mode: u32) -> Result<(), i32> {
    // SAFETY: fchmod only affects the descriptor.
    status(unsafe { libc::fchmod(fd, mode as libc::mode_t) })
}

/// Closes and reports what a plain drop would hide.
pub fn close(fd: std::os::fd::OwnedFd) -> Result<(), i32> {
    use std::os::fd::IntoRawFd;
    // SAFETY: the descriptor is owned and given up here.
    let result = status(unsafe { libc::close(fd.into_raw_fd()) });
    #[cfg(test)]
    let result = result.and(world::closed());
    result
}

/// How many links one path may lead through.
const MAX_LINKS: usize = 40;

/// The path without links, dots and doubled slashes. As in btoml, every link on the way has to
/// hold UTF-8, even one that the result does not show. Whether the result exists is not checked.
pub fn resolve(path: &str) -> Result<Vec<u8>, i32> {
    use std::os::unix::ffi::OsStringExt;
    #[cfg(test)]
    world::before_resolve();
    let code = |e: std::io::Error| e.raw_os_error().unwrap_or(libc::EINVAL);
    let text = |p: std::path::PathBuf| {
        let text = String::from_utf8(p.into_os_string().into_vec());
        text.map_err(|_| libc::EINVAL)
    };
    let mut full = path.to_string();
    if !path.starts_with('/') {
        full = format!("{}/{path}", text(std::env::current_dir().map_err(code)?)?);
    }
    // What is left to walk, the next part last.
    let mut queue: Vec<String> = full.split('/').rev().map(String::from).collect();
    let mut done: Vec<String> = Vec::new();
    let mut links = 0;
    while let Some(part) = queue.pop() {
        match &*part {
            "" | "." => continue,
            ".." => {
                done.pop();
                continue;
            }
            _ => done.push(part),
        }
        let link = match std::fs::read_link(format!("/{}", done.join("/"))) {
            Ok(link) => text(link)?,
            Err(e) => match code(e) {
                // Not a link, or missing.
                libc::EINVAL | libc::ENOENT => continue,
                other => return Err(other),
            },
        };
        links += 1;
        if links > MAX_LINKS {
            return Err(libc::ELOOP);
        }
        if link.starts_with('/') {
            done.clear();
        } else {
            done.pop();
        }
        queue.extend(link.split('/').rev().map(String::from));
    }
    Ok(format!("/{}", done.join("/")).into_bytes())
}

/// Everything left to read. `hint` is the expected size.
pub fn read_all(fd: c_int, hint: usize) -> Result<Vec<u8>, i32> {
    let mut buf = vec![0; hint.max(64 * 1024) + 1];
    let mut n = 0;
    loop {
        if n == buf.len() {
            buf.resize(n * 2, 0);
        }
        match read(fd, &mut buf[n..])? {
            0 => break,
            got => n += got,
        }
    }
    buf.truncate(n);
    Ok(buf)
}

/// The contents of a regular file, mapped into memory.
pub struct Map {
    start: std::ptr::NonNull<u8>,
    len: usize,
}

impl Map {
    /// Maps the whole file. `None` for an empty one and for what cannot be mapped.
    pub fn new(fd: c_int) -> Option<Map> {
        #[cfg(test)]
        if !world::may_map() {
            return None;
        }
        let st = fstat(fd).ok()?;
        let len = usize::try_from(st.st_size).ok().filter(|n| *n > 0)?;
        if st.st_mode & libc::S_IFMT != libc::S_IFREG {
            return None;
        }
        let (prot, flags) = (libc::PROT_READ, libc::MAP_PRIVATE);
        // SAFETY: a new private read-only mapping touches no existing memory.
        let start = unsafe { libc::mmap(std::ptr::null_mut(), len, prot, flags, fd, 0) };
        if start == libc::MAP_FAILED {
            return None;
        }
        let start = std::ptr::NonNull::new(start.cast())?;
        Some(Map { start, len })
    }
}

impl std::ops::Deref for Map {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        // SAFETY: the mapping holds `len` bytes until it is dropped. As with btoml, a file that
        // is cut short meanwhile ends the process with SIGBUS.
        unsafe { std::slice::from_raw_parts(self.start.as_ptr(), self.len) }
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        // SAFETY: this is the mapping made in `new`, and nothing borrows it any more.
        unsafe { libc::munmap(self.start.as_ptr().cast(), self.len) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;

    #[test]
    fn links_are_followed_only_while_they_hold_utf_8() {
        let dir = tempfile::tempdir().unwrap();
        // The directory may itself be behind a link, as on macOS.
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let at = |name: &str| {
            dir.path()
                .join(name)
                .into_os_string()
                .into_string()
                .unwrap()
        };
        let resolved = |name: &str| resolve(&at(name));
        std::fs::create_dir(at("sub")).unwrap();
        std::fs::write(at("sub/real"), "").unwrap();
        symlink("sub/../sub//./real", at("one")).unwrap();
        symlink(at("one"), at("two")).unwrap();
        symlink("sub", at("dir")).unwrap();
        symlink("loop", at("loop")).unwrap();
        let real = root.join("sub/real");
        for name in ["one", "two", "dir/real", "dir/../two"] {
            assert_eq!(resolved(name).unwrap(), real.as_os_str().as_bytes());
        }
        assert_eq!(resolved("loop"), Err(libc::ELOOP));

        // Some systems refuse to make such a link.
        let odd = OsStr::from_bytes(b"target-\xff");
        if symlink(odd, at("raw")).is_ok() {
            symlink("raw", at("chain")).unwrap();
            assert_eq!(resolved("raw"), Err(libc::EINVAL));
            assert_eq!(resolved("chain"), Err(libc::EINVAL));
            // The name that is not UTF-8 is gone from the result.
            symlink(OsStr::from_bytes(b"\xff/../sub/real"), at("back")).unwrap();
            assert_eq!(resolved("back"), Err(libc::EINVAL));
        } else {
            eprintln!("no links with other names here");
        }
    }
}
