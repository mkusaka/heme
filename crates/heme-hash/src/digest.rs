//! Digests of files and standard input.
use crate::sys;
use heme_blake3::{self as blake3, CHUNK, Cv};
use rayon::prelude::*;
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
const TILE_CHUNKS: u64 = (TILE / CHUNK) as u64;
/// Smallest file whose BLAKE3 tree is hashed in parallel.
const PARALLEL_MIN: u64 = 8 * TILE as u64;
/// Tiles that are hashed before their chaining values are merged.
const WAVE: u64 = 256;
/// Half a pipe, so that the writer fills one half while the other one is hashed.
const PIPE: usize = 32 * 1024;

thread_local! {
    static BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with_buf<T>(f: impl FnOnce(&mut [u8]) -> T) -> T {
    BUF.with_borrow_mut(|b| {
        b.resize(TILE, 0);
        f(b)
    })
}

fn digest_slice(d: &[u8], alg: Alg) -> Digest {
    match alg {
        Alg::Blake3 => blake3::hash(d),
        Alg::Sha256 => sha2::Sha256::digest(d).into(),
    }
}

/// The complete subtrees of an input from left to right, with their sizes in chunks. The last one
/// waits, because the root is merged differently.
#[derive(Default)]
struct Tree {
    done: Vec<(Cv, u64)>,
    pending: Option<(Cv, u64)>,
}

impl Tree {
    fn merge(&mut self, (mut cv, mut size): (Cv, u64), last: bool) {
        while let Some((left, n)) = self.done.last()
            && *n == size
            && (!last || self.done.len() > 1)
        {
            cv = blake3::parent_cv(left, &cv);
            size *= 2;
            self.done.pop();
        }
        self.done.push((cv, size));
    }
    fn push(&mut self, cv: Cv, size: u64) {
        if let Some(p) = self.pending.replace((cv, size)) {
            self.merge(p, false);
        }
    }
    /// Less than a tile at the end of the input. `counter` is the number of its first chunk.
    fn push_tail(&mut self, mut d: &[u8], mut counter: u64) {
        let whole = d.len() / CHUNK;
        let mut size = TILE / CHUNK / 2;
        while size > 0 {
            if whole & size != 0 {
                let (now, rest) = d.split_at(size * CHUNK);
                self.push(blake3::subtree_cv(now, counter), size as u64);
                counter += size as u64;
                d = rest;
            }
            size /= 2;
        }
        if !d.is_empty() {
            self.push(blake3::chunk_cv(d, counter), 1);
        }
    }
    /// The hash of an input of at least two subtrees.
    fn finish(mut self) -> Digest {
        if let Some(p) = self.pending.take() {
            self.merge(p, true);
        }
        let mut right = self.done.pop().map_or([0; 8], |(cv, _)| cv);
        while self.done.len() > 1
            && let Some((left, _)) = self.done.pop()
        {
            right = blake3::parent_cv(&left, &right);
        }
        let left = self.done.pop().map_or([0; 8], |(cv, _)| cv);
        blake3::parent_root(&left, &right)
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

/// Hashes the rest of `fd` in order. `regular` files are read in whole tiles; a pipe is hashed as
/// it arrives, so the writer and the hash overlap.
fn stream(fd: c_int, alg: Alg, regular: bool) -> Result<Digest, i32> {
    with_buf(|buf| {
        let mut n = 0;
        if regular {
            n = fill(fd, buf, None)?;
            if n < buf.len() {
                return Ok(digest_slice(&buf[..n], alg));
            }
        }
        if alg == Alg::Sha256 {
            let step = if regular { TILE } else { PIPE };
            let mut h = sha2::Sha256::new();
            loop {
                h.update(&buf[..n]);
                n = sys::read(fd, &mut buf[..step], None)?;
                if n == 0 {
                    return Ok(h.finalize().into());
                }
            }
        }
        if regular {
            // Two halves, because this may be the whole input.
            let mut tree = Tree::default();
            let half = TILE_CHUNKS / 2;
            let (left, right) = buf.split_at(TILE / 2);
            tree.push(blake3::subtree_cv(left, 0), half);
            tree.push(blake3::subtree_cv(right, half), half);
            let mut chunks = TILE_CHUNKS;
            loop {
                let n = fill(fd, buf, None)?;
                if n < buf.len() {
                    tree.push_tail(&buf[..n], chunks);
                    return Ok(tree.finish());
                }
                tree.push(blake3::subtree_cv(buf, chunks), TILE_CHUNKS);
                chunks += TILE_CHUNKS;
            }
        }
        let mut h = blake3::Hasher::new();
        loop {
            let n = sys::read(fd, buf, None)?;
            if n == 0 {
                return Ok(h.finish());
            }
            h.update(&buf[..n]);
        }
    })
}

/// Hashes `cvs.len()` tiles from tile `first` on. False when they cannot all be read.
fn hash_tiles(fd: c_int, first: u64, cvs: &mut [Cv]) -> bool {
    with_buf(|buf| {
        (first..).zip(cvs).all(|(tile, cv)| {
            let whole = fill(fd, buf, Some(tile * TILE as u64)) == Ok(buf.len());
            if whole {
                *cv = blake3::subtree_cv(buf, tile * TILE_CHUNKS);
            }
            whole
        })
    })
}

/// Hashes a file of at least two tiles in parallel. `None` when it changed while it was read.
fn blake3_parallel(fd: c_int, len: u64, wave: u64) -> Option<Digest> {
    let tiles = len / TILE as u64;
    if tiles < 2 || wave == 0 {
        return None;
    }
    let workers = rayon::current_num_threads();
    let mut cvs = vec![[0; 8]; tiles.min(wave) as usize];
    let mut tree = Tree::default();
    let mut done = 0;
    while done < tiles {
        cvs.truncate((tiles - done) as usize);
        let share = cvs.len().div_ceil(workers);
        let parts = cvs.par_chunks_mut(share).enumerate();
        if !parts
            .map(|(i, part)| hash_tiles(fd, done + (i * share) as u64, part))
            .reduce(|| true, |a, b| a && b)
        {
            return None;
        }
        for cv in &cvs {
            tree.push(*cv, TILE_CHUNKS);
        }
        done += cvs.len() as u64;
    }
    let at = tiles * TILE as u64;
    let tail = (len - at) as usize;
    with_buf(|buf| {
        let tail = &mut buf[..tail];
        if fill(fd, tail, Some(at)).ok()? < tail.len() || sys::fstat(fd).ok()?.st_size as u64 != len
        {
            return None;
        }
        tree.push_tail(tail, tiles * TILE_CHUNKS);
        Some(tree.finish())
    })
}

fn is_regular(st: &libc::stat) -> bool {
    st.st_mode & libc::S_IFMT == libc::S_IFREG
}

pub fn digest_fd(fd: c_int, alg: Alg) -> Result<Digest, i32> {
    digest_open(fd, &sys::fstat(fd)?, alg)
}

fn digest_open(fd: c_int, st: &libc::stat, alg: Alg) -> Result<Digest, i32> {
    let regular = is_regular(st);
    let len = st.st_size.max(0) as u64;
    if regular
        && alg == Alg::Blake3
        && len >= PARALLEL_MIN
        && sys::seek(fd, 0, libc::SEEK_CUR) == 0
        && let Some(d) = blake3_parallel(fd, len, WAVE)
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

/// Fewer files than this are not worth waking the workers for.
const MANY: usize = 32;

/// The digests of the regular files among `files`, in equal shares for the workers. `None` stands
/// for everything else, and for all of a short list.
pub fn digest_many<T: Sync>(
    files: &[T],
    of: impl Fn(&T) -> Option<(&[u8], Alg)> + Sync,
) -> Vec<Option<Result<Digest, i32>>> {
    let mut out = vec![None; files.len()];
    if files.len() >= MANY {
        let share = files.len().div_ceil(rayon::current_num_threads());
        let parts = out.par_chunks_mut(share).zip(files.par_chunks(share));
        parts.for_each(|(out, files)| {
            for (o, f) in out.iter_mut().zip(files) {
                *o = of(f).and_then(|(path, alg)| digest_if_regular(path, alg));
            }
        });
    }
    out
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
        Ok(st) => Some(digest_open(fd.as_raw_fd(), &st, alg)),
        Err(e) => Some(Err(e)),
    }
}

#[cfg(test)]
pub mod bhash_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_parallel_tree_matches_one_shot_hashing() {
        let data: Vec<u8> = (0..5 * TILE + 777).map(|i| (i * 7 / 3) as u8).collect();
        for len in [
            2 * TILE,
            2 * TILE + 1,
            3 * TILE + 1024,
            4 * TILE,
            5 * TILE - 1,
            data.len(),
        ] {
            let mut f = tempfile::tempfile().unwrap();
            f.write_all(&data[..len]).unwrap();
            for wave in [1, 2, 3, WAVE] {
                assert_eq!(
                    blake3_parallel(f.as_raw_fd(), len as u64, wave),
                    Some(blake3::hash(&data[..len])),
                    "{len}"
                );
            }
            assert_eq!(blake3_parallel(f.as_raw_fd(), len as u64 + 1, WAVE), None);
        }
    }
}
