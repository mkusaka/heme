//! Reading a file to edit it in place, and replacing files atomically.
use crate::sys;
use std::ffi::OsStr;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

type Outcome<T> = Result<T, i32>;

/// Device and inode.
type Id = (u64, u64);

/// A file system without inode numbers cannot tell whether a file is still the same.
fn id(st: &libc::stat) -> Outcome<Id> {
    match st.st_ino {
        0 => Err(libc::EINVAL),
        ino => Ok((st.st_dev as u64, ino)),
    }
}

fn kind(st: &libc::stat) -> libc::mode_t {
    st.st_mode & libc::S_IFMT
}

fn regular(st: &libc::stat) -> Outcome<()> {
    match kind(st) {
        libc::S_IFREG => Ok(()),
        libc::S_IFDIR => Err(libc::EISDIR),
        _ => Err(libc::EINVAL),
    }
}

/// `path` without its last component, `.` when nothing is left.
fn parent(path: &[u8]) -> Outcome<&[u8]> {
    let dir = Path::new(OsStr::from_bytes(path)).parent();
    match dir.ok_or(libc::EINVAL)?.as_os_str().as_bytes() {
        [] => Ok(b"."),
        dir => Ok(dir),
    }
}

/// A file open for editing. The descriptor stays open so that its inode cannot be reused.
pub struct Target {
    fd: OwnedFd,
    path: Vec<u8>,
    id: Id,
    at: Place,
}

/// Where the new contents go.
#[derive(PartialEq)]
struct Place {
    path: Vec<u8>,
    linked: bool,
    dir: Id,
}

impl Target {
    /// Opens a regular file, or a link to one, and reads it.
    pub fn open(path: &[u8]) -> Outcome<(Target, Vec<u8>)> {
        if path.is_empty() {
            return Err(libc::ENOENT);
        }
        if path.ends_with(b"/") {
            let st = sys::stat(path, true)?;
            let dir = kind(&st) == libc::S_IFDIR;
            return Err(if dir { libc::EISDIR } else { libc::ENOTDIR });
        }
        // Without O_NONBLOCK a FIFO nobody writes to would hang.
        let fd = sys::open(path, libc::O_RDONLY | libc::O_NONBLOCK, 0)?;
        let st = sys::fstat(fd.as_raw_fd())?;
        regular(&st)?;
        let id = id(&st)?;
        let at = place(path, id)?;
        let text = sys::read_all(fd.as_raw_fd(), st.st_size as usize)?;
        let path = path.to_vec();
        Ok((Target { fd, path, id, at }, text))
    }

    /// Replaces the file, which must still be the one that was opened. A link stays a link.
    pub fn replace(self, text: &[u8]) -> Outcome<()> {
        if place(&self.path, self.id)? != self.at {
            return Err(libc::EINVAL);
        }
        sys::close(self.fd)?;
        write(&self.at.path, text)
    }

    /// Leaves the file as it is.
    pub fn close(self) -> Outcome<()> {
        sys::close(self.fd)
    }
}

/// Finds the file with identity `want` at `path`.
fn place(path: &[u8], want: Id) -> Outcome<Place> {
    let mut st = sys::stat(path, false)?;
    let linked = kind(&st) == libc::S_IFLNK;
    let mut path = path.to_vec();
    if linked {
        let text = std::str::from_utf8(&path).map_err(|_| libc::EINVAL)?;
        path = sys::resolve(text)?;
        st = sys::stat(&path, false)?;
    }
    regular(&st)?;
    let dir = sys::stat(parent(&path)?, true)?;
    if kind(&dir) != libc::S_IFDIR {
        return Err(libc::ENOTDIR);
    }
    if id(&st)? != want {
        return Err(libc::EINVAL);
    }
    let dir = id(&dir)?;
    Ok(Place { path, linked, dir })
}

/// Writes the file given with `--output`: a device or pipe directly, anything else atomically.
pub fn output(path: &[u8], text: &[u8]) -> Outcome<()> {
    let special = |st: libc::stat| !matches!(kind(&st), libc::S_IFREG | libc::S_IFDIR);
    if sys::stat(path, true).is_ok_and(special) {
        let fd = sys::open(path, libc::O_WRONLY, 0)?;
        sys::write_all(fd.as_raw_fd(), text)?;
        return sys::close(fd);
    }
    write(path, text)
}

/// Replaces `path` through a synced temporary file next to it. An existing file keeps its
/// permission bits; a new one is private.
fn write(path: &[u8], text: &[u8]) -> Outcome<()> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    if path.ends_with(b"/") {
        return Err(sys::open(path, libc::O_RDONLY, 0)
            .err()
            .unwrap_or(libc::EISDIR));
    }
    let shown = Path::new(OsStr::from_bytes(path));
    // `Path` drops a final `.`, which names no file.
    let last = path.rsplit(|b| *b == b'/').next().unwrap_or_default();
    let named = matches!(shown.components().next_back(), Some(Component::Normal(_)));
    if !named || last == b"." {
        return Err(libc::EINVAL);
    }
    let dir = parent(path)?;
    let mode = match sys::stat(path, false) {
        Ok(st) if kind(&st) == libc::S_IFREG => Some(st.st_mode as u32 & 0o777),
        Ok(_) | Err(libc::ENOENT) => None,
        Err(e) => return Err(e),
    };
    let (fd, temp) = staging(dir, last)?;
    let filled = sys::write_all(fd.as_raw_fd(), text)
        .and_then(|()| mode.map_or(Ok(()), |m| sys::chmod(fd.as_raw_fd(), m)))
        .and_then(|()| sys::sync(fd.as_raw_fd()))
        .and_then(|()| sys::close(fd))
        .and_then(|()| {
            let from = Path::new(OsStr::from_bytes(&temp));
            std::fs::rename(from, shown).map_err(|e| e.raw_os_error().unwrap_or(libc::EIO))
        });
    if filled.is_err() {
        let _ = std::fs::remove_file(OsStr::from_bytes(&temp));
        return filled;
    }
    let dir = sys::open(dir, libc::O_RDONLY, 0)?;
    sys::sync(dir.as_raw_fd())
}

/// A new file in `dir` that only this process knows.
fn staging(dir: &[u8], leaf: &[u8]) -> Outcome<(OwnedFd, Vec<u8>)> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seed = now.map_or(0, |d| d.as_nanos() as u64);
    for attempt in 0..64 {
        let tail = format!(
            ".heme-tmp-{}-{}",
            std::process::id(),
            seed.wrapping_add(attempt)
        );
        // A file name holds at most 255 bytes, and some file systems want UTF-8.
        let mut keep = leaf.len().min(254 - tail.len());
        while keep < leaf.len() && keep > 0 && leaf[keep] & 0xc0 == 0x80 {
            keep -= 1;
        }
        let temp = [dir, b"/.", &leaf[..keep], tail.as_bytes()].concat();
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL;
        match sys::open(&temp, flags, 0o600) {
            Ok(fd) => return Ok((fd, temp)),
            Err(libc::EEXIST) => {}
            Err(e) => return Err(e),
        }
    }
    Err(libc::EEXIST)
}
