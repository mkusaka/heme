//! Digests of files and standard input.
use crate::sys;
use blake3::hazmat::{self, ChainingValue, HasherExt, Mode};
use sha2::Digest as _;
use std::cell::RefCell;
use std::ffi::{CString, c_int};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alg {
    Blake3,
    Sha256,
}

pub type Digest = [u8; 32];

/// One read, and one BLAKE3 subtree: a power of two that fits the L2 cache.
const TILE: usize = 256 * 1024;
/// Smallest file whose BLAKE3 tree is hashed in parallel.
const PARALLEL_MIN: u64 = 2 * 1024 * 1024;

thread_local! {
    static BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with_buf<T>(f: impl FnOnce(&mut [u8]) -> T) -> T {
    BUF.with_borrow_mut(|b| {
        b.resize(TILE, 0);
        f(b)
    })
}

enum State {
    Blake3(Box<blake3::Hasher>),
    Sha256(sha2::Sha256),
}

impl State {
    fn new(alg: Alg) -> State {
        match alg {
            Alg::Blake3 => State::Blake3(Box::new(blake3::Hasher::new())),
            Alg::Sha256 => State::Sha256(sha2::Sha256::new()),
        }
    }
    fn update(&mut self, data: &[u8]) {
        match self {
            State::Blake3(h) => {
                h.update(data);
            }
            State::Sha256(h) => h.update(data),
        }
    }
    fn finish(self) -> Digest {
        match self {
            State::Blake3(h) => *h.finalize().as_bytes(),
            State::Sha256(h) => h.finalize().into(),
        }
    }
}

/// Reads until `buf` is full or the input ends.
fn fill(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    let mut n = 0;
    while n < buf.len() {
        let got = sys::read(fd, &mut buf[n..], at.map(|a| a + n as u64))?;
        if got == 0 {
            break;
        }
        n += got;
    }
    Ok(n)
}

fn stream(fd: c_int, alg: Alg, regular: bool) -> Result<Digest, i32> {
    with_buf(|buf| {
        let mut h = State::new(alg);
        loop {
            // A pipe is hashed as it arrives, so the writer and the hash overlap.
            let n = if regular {
                fill(fd, buf, None)?
            } else {
                sys::read(fd, buf, None)?
            };
            if n == 0 {
                return Ok(h.finish());
            }
            h.update(&buf[..n]);
        }
    })
}

/// The chaining value of `len` bytes at `at`; `None` when they cannot all be read.
fn subtree(fd: c_int, at: u64, len: u64) -> Option<ChainingValue> {
    if len <= TILE as u64 {
        return with_buf(|buf| {
            let buf = &mut buf[..len as usize];
            if fill(fd, buf, Some(at)).ok()? < buf.len() {
                return None;
            }
            let mut h = blake3::Hasher::new();
            h.set_input_offset(at).update(buf);
            Some(h.finalize_non_root())
        });
    }
    let (l, r) = halves(fd, at, len)?;
    Some(hazmat::merge_subtrees_non_root(&l, &r, Mode::Hash))
}

fn halves(fd: c_int, at: u64, len: u64) -> Option<(ChainingValue, ChainingValue)> {
    let left = hazmat::left_subtree_len(len);
    let (l, r) = rayon::join(
        || subtree(fd, at, left),
        || subtree(fd, at + left, len - left),
    );
    Some((l?, r?))
}

/// `None` when the file changed while it was read.
fn blake3_parallel(fd: c_int, len: u64) -> Option<Digest> {
    let (l, r) = halves(fd, 0, len)?;
    let root = hazmat::merge_subtrees_root(&l, &r, Mode::Hash);
    (sys::fstat(fd).ok()?.st_size as u64 == len).then(|| *root.as_bytes())
}

fn is_regular(st: &libc::stat) -> bool {
    st.st_mode & libc::S_IFMT == libc::S_IFREG
}

pub fn digest_fd(fd: c_int, alg: Alg) -> Result<Digest, i32> {
    let st = sys::fstat(fd)?;
    let regular = is_regular(&st);
    let len = st.st_size.max(0) as u64;
    if regular
        && alg == Alg::Blake3
        && len >= PARALLEL_MIN
        && sys::seek(fd, 0, libc::SEEK_CUR) == 0
        && let Some(d) = blake3_parallel(fd, len)
    {
        // The next reader of a shared descriptor sees it consumed.
        sys::seek(fd, len as i64, libc::SEEK_SET);
        return Ok(d);
    }
    stream(fd, alg, regular)
}

fn open(path: &[u8], flags: c_int) -> Result<OwnedFd, i32> {
    let p = CString::new(path).map_err(|_| libc::EINVAL)?;
    loop {
        // SAFETY: `p` is NUL-terminated.
        let fd = unsafe { libc::open(p.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC | flags) };
        if fd >= 0 {
            // SAFETY: open just returned this descriptor and nothing else owns it.
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        match sys::errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

pub fn open_list(path: &[u8]) -> Result<OwnedFd, i32> {
    open(path, 0)
}

pub fn digest_path(path: &[u8], alg: Alg) -> Result<Digest, i32> {
    digest_fd(open(path, 0)?.as_raw_fd(), alg)
}

/// The digest when `path` is a regular file, which can be read in any order and never blocks.
/// Descriptor paths share an offset with this process, so they are left to the caller too.
pub fn digest_if_regular(path: &[u8], alg: Alg) -> Option<Result<Digest, i32>> {
    let shared: [&[u8]; 3] = [b"/dev/", b"/proc/self/fd/", b"/proc/thread-self/fd/"];
    if path == b"-" || shared.iter().any(|p| path.starts_with(p)) {
        return None;
    }
    if !sys::stat(path).is_ok_and(|st| is_regular(&st)) {
        return None;
    }
    // Not blocking, in case the file was replaced by a FIFO since the stat.
    let fd = match open(path, libc::O_NONBLOCK) {
        Ok(fd) => fd,
        Err(e) => return Some(Err(e)),
    };
    match sys::fstat(fd.as_raw_fd()) {
        Ok(st) if !is_regular(&st) => None,
        Ok(_) => Some(digest_fd(fd.as_raw_fd(), alg)),
        Err(e) => Some(Err(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_parallel_tree_matches_one_shot_hashing() {
        let data: Vec<u8> = (0..5 * TILE + 777).map(|i| (i * 7 / 3) as u8).collect();
        let tile = TILE;
        for len in [
            1025,
            tile,
            tile + 1,
            2 * tile - 1,
            2 * tile,
            3 * tile + 1024,
            4 * tile,
            data.len(),
        ] {
            let mut f = tempfile::tempfile().unwrap();
            f.write_all(&data[..len]).unwrap();
            assert_eq!(
                blake3_parallel(f.as_raw_fd(), len as u64),
                Some(*blake3::hash(&data[..len]).as_bytes()),
                "{len}"
            );
            assert_eq!(blake3_parallel(f.as_raw_fd(), len as u64 + 1), None);
        }
    }
}
