//! Files that cannot be opened, or whose content comes in given pieces or fails.
use std::cell::RefCell;
use std::ffi::c_int;
use std::os::fd::AsRawFd;

#[derive(Default)]
struct Faults {
    /// Opening fails with this.
    open: Option<i32>,
    /// The number of the read that fails, and its error.
    read: Option<(usize, i32)>,
    /// What the reads give.
    chunks: Vec<Vec<u8>>,
    opens: usize,
    reads: usize,
}

thread_local! {
    static FAULTS: RefCell<Option<Faults>> = const { RefCell::new(None) };
}

/// Lets the next file that this thread opens fail in this way.
pub fn arm(open: Option<i32>, read: Option<(usize, i32)>, chunks: &[&[u8]]) {
    FAULTS.set(Some(Faults {
        open,
        read,
        chunks: chunks.iter().map(|c| c.to_vec()).collect(),
        ..Default::default()
    }));
}

/// Ends the faults. Returns how often a file was opened, closed and read.
pub fn disarm(path: &str) -> (usize, usize, usize) {
    let f = FAULTS.take().unwrap();
    // A file that is still open somewhere keeps its lock.
    let again = std::fs::File::open(path).unwrap();
    // SAFETY: flock only takes a descriptor, which is open.
    let free = unsafe { libc::flock(again.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    (f.opens, f.opens - usize::from(!free), f.reads)
}

pub fn before_open() -> Result<(), i32> {
    FAULTS.with_borrow(|f| match f {
        Some(Faults { open: Some(e), .. }) => Err(*e),
        _ => Ok(()),
    })
}

pub fn opened(fd: c_int) {
    FAULTS.with_borrow_mut(|f| {
        if let Some(f) = f {
            f.opens += 1;
            // SAFETY: flock only takes a descriptor, which is open.
            assert_eq!(unsafe { libc::flock(fd, libc::LOCK_EX) }, 0);
        }
    });
}

/// What a read gives, or `None` without faults.
pub fn read(buf: &mut Vec<u8>) -> Option<Result<usize, i32>> {
    FAULTS.with_borrow_mut(|f| {
        let f = f.as_mut()?;
        f.reads += 1;
        if let Some((n, e)) = f.read
            && n == f.reads
        {
            return Some(Err(e));
        }
        let chunk = f.chunks.get(f.reads - 1).cloned().unwrap_or_default();
        buf.extend_from_slice(&chunk);
        Some(Ok(chunk.len()))
    })
}
