//! Opening, sizing and reading inputs, in parallel for large regular files.
use crate::count::{Counts, Encoding, Wants};
use crate::sys;
use std::ffi::{CString, c_int};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

/// The size of one read: larger than the pipe buffer, small enough to stay in the L2 cache.
const READ: usize = 256 * 1024;
/// Smallest file worth starting threads for.
const PARALLEL_MIN: u64 = 8 * 1024 * 1024;
const MAX_STRIPES: u64 = 4;
/// The size of one read of a stripe.
const STRIPE_CHUNK: u64 = 512 * 1024;
/// How far to look for a line end when cutting a file; longer lines are counted sequentially.
const CUT_WINDOW: u64 = 256 * 1024;

/// What `stat` says about an input. It decides the column width before anything is read.
#[derive(Clone, Copy, Default)]
pub struct Size {
    pub known: bool,
    pub regular: bool,
    pub len: u64,
}

pub struct Job {
    pub wants: Wants,
    pub enc: Encoding,
}

impl Job {
    /// Whether the size of a regular file answers the question.
    pub fn size_is_enough(&self) -> bool {
        self.wants.is_size(self.enc)
    }
}

fn describe(st: &libc::stat) -> Size {
    Size {
        known: true,
        regular: st.st_mode & libc::S_IFMT == libc::S_IFREG,
        len: st.st_size.max(0) as u64,
    }
}

fn fstat(fd: c_int) -> Option<libc::stat> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `st` is writable; it is read only when fstat reports success.
    unsafe { (libc::fstat(fd, st.as_mut_ptr()) == 0).then(|| st.assume_init()) }
}

pub fn stat_path(path: &[u8]) -> Size {
    let Ok(p) = CString::new(path) else {
        return Size::default();
    };
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `p` is NUL-terminated; `st` is read only when stat reports success.
    unsafe {
        if libc::stat(p.as_ptr(), st.as_mut_ptr()) == 0 {
            describe(&st.assume_init())
        } else {
            Size::default()
        }
    }
}

pub fn stat_fd(fd: c_int) -> Size {
    fstat(fd).map_or_else(Size::default, |st| describe(&st))
}

/// Whether `fd` is on a file system that the kernel makes up, where a size is not what a read
/// returns.
#[cfg(target_os = "linux")]
fn is_pseudo(fd: c_int) -> bool {
    let mut fs = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `fs` is writable; it is read only when fstatfs reports success.
    let kind = unsafe {
        if libc::fstatfs(fd, fs.as_mut_ptr()) != 0 {
            return false;
        }
        fs.assume_init().f_type
    };
    // proc, sysfs, cgroup 1 and 2, debugfs, tracefs, securityfs, selinuxfs, smackfs, devpts,
    // pstore, efivarfs, bpf, binfmt_misc, configfs, nsfs and others.
    matches!(
        kind as u32,
        0x9FA0
            | 0x6265_6572
            | 0x27_E0EB
            | 0x6367_7270
            | 0x6462_6720
            | 0x7472_6163
            | 0x7363_6673
            | 0xF97C_FF8C
            | 0x4341_5D53
            | 0x1373
            | 0x1CD1
            | 0x6165_676C
            | 0xDE5E_81E4
            | 0xCAFE_4A11
            | 0x4249_4E4D
            | 0x6265_6570
            | 0x6573_5543
            | 0x6E73_6673
    )
}

#[cfg(not(target_os = "linux"))]
fn is_pseudo(_: c_int) -> bool {
    false
}

/// The size of a regular file when it can be believed. Linux pseudo files claim a size they do
/// not have, always with no blocks allocated, so those are read.
fn trusted_len(fd: c_int) -> Option<u64> {
    let st = fstat(fd)?;
    let s = describe(&st);
    (s.regular && (st.st_blocks > 0 || !is_pseudo(fd))).then_some(s.len)
}

/// Moves `fd` to its end and returns how many bytes were left, which is what the next command that
/// shares the descriptor sees. `None` when the input has to be read.
fn rest_to_end(fd: c_int) -> Option<u64> {
    // SAFETY: lseek only moves the offset of the descriptor.
    let seek = |whence| unsafe { libc::lseek(fd, 0, whence) };
    let now = seek(libc::SEEK_CUR);
    if now < 0 {
        return None;
    }
    trusted_len(fd)?;
    let end = seek(libc::SEEK_END);
    (end >= 0).then(|| (end - now).max(0) as u64)
}

/// How many threads may count a large file.
fn width() -> u64 {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get() as u64)
        .min(MAX_STRIPES)
}

pub fn count_path(path: &[u8], job: &Job, buf: &mut Vec<u8>) -> Result<Counts, i32> {
    let p = CString::new(path).map_err(|_| libc::EINVAL)?;
    let fd = loop {
        // SAFETY: `p` is NUL-terminated.
        let fd = unsafe { libc::open(p.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC) };
        if fd >= 0 {
            // SAFETY: open just returned this descriptor and nothing else owns it.
            break unsafe { OwnedFd::from_raw_fd(fd) };
        }
        match sys::errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    };
    count_fd(fd.as_raw_fd(), job, width, buf)
}

/// Counts an open file from its start. `width` is only asked for files that are worth threads.
fn count_fd(
    fd: c_int,
    job: &Job,
    width: impl FnOnce() -> u64,
    buf: &mut Vec<u8>,
) -> Result<Counts, i32> {
    match trusted_len(fd) {
        Some(len) if job.size_is_enough() && len > 0 => return Ok(Counts::from_size(len, job.enc)),
        Some(len) if len >= PARALLEL_MIN => {
            if let Some(c) = count_parallel(fd, len, job, width()) {
                return Ok(c);
            }
        }
        _ => {}
    }
    count_stream(fd, job, buf)
}

/// Counts standard input from its current offset. A size-only count still moves the offset to the
/// end, so the next command sharing the descriptor sees it consumed.
pub fn count_stdin(job: &Job, buf: &mut Vec<u8>) -> Result<Counts, i32> {
    // SAFETY: lseek only reports the offset of standard input here.
    let now = || unsafe { libc::lseek(0, 0, libc::SEEK_CUR) };
    if job.size_is_enough()
        && trusted_len(0).is_some_and(|len| (0..len as i64).contains(&(now() as i64)))
        && let Some(rest) = rest_to_end(0)
    {
        return Ok(Counts::from_size(rest, job.enc));
    }
    count_stream(0, job, buf)
}

/// The most one call reads. macOS refuses more than `i32::MAX`.
const READ_MAX: usize = 1 << 30;

fn read(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    loop {
        let (p, len) = (buf.as_mut_ptr().cast(), buf.len().min(READ_MAX));
        // SAFETY: `p` and `len` describe the writable slice `buf`.
        let n = unsafe {
            match at {
                Some(at) => libc::pread(fd, p, len, at as libc::off_t),
                None => libc::read(fd, p, len),
            }
        };
        if n >= 0 {
            return Ok(n as usize);
        }
        match sys::errno() {
            libc::EINTR => {}
            e => return Err(e),
        }
    }
}

fn count_stream(fd: c_int, job: &Job, buf: &mut Vec<u8>) -> Result<Counts, i32> {
    if buf.len() < READ {
        buf.resize(READ, 0);
    }
    let mut c = Counts::new(job.enc);
    loop {
        match read(fd, &mut buf[..READ], None)? {
            0 => break,
            got => c.scan(&buf[..got], job.wants),
        }
    }
    c.finish(job.wants);
    Ok(c)
}

/// Fills `buf` from `at` on; `None` when the file ends before.
fn read_exact(fd: c_int, buf: &mut [u8], at: u64) -> Option<()> {
    let mut done = 0;
    while done < buf.len() {
        match read(fd, &mut buf[done..], Some(at + done as u64)).ok()? {
            0 => return None,
            got => done += got,
        }
    }
    Some(())
}

/// Counts the bytes `from..to` of a file of `len` bytes. A scalar that starts in them counts here
/// also when it ends behind them; the next stripe then sees continuation bytes, which count
/// nothing. With `lines` the stripe has to end with a line instead, unless it is the last one.
/// `None` when the file is not what it was; the caller then streams it.
fn count_stripe(
    fd: c_int,
    (from, to): (u64, u64),
    len: u64,
    job: &Job,
    lines: bool,
) -> Option<Counts> {
    if from > to || to > len || i64::try_from(len).is_err() || fd < 0 {
        return None;
    }
    let mut buf = vec![0; STRIPE_CHUNK.min(to - from) as usize];
    let mut c = Counts::new(job.enc);
    let mut at = from;
    while at < to {
        let part = &mut buf[..(to - at).min(STRIPE_CHUNK) as usize];
        read_exact(fd, part, at)?;
        at += part.len() as u64;
        if lines && at == to && to < len && part.last() != Some(&b'\n') {
            return None;
        }
        c.scan(part, job.wants);
    }
    if c.need() > 0 && to < len {
        let mut rest = [0; 5];
        let rest = &mut rest[..c.need().min(len - to) as usize];
        read_exact(fd, rest, to)?;
        for b in rest.iter().take_while(|b| **b & 0xc0 == 0x80) {
            c.step(*b, job.wants);
        }
    }
    c.finish(job.wants);
    Some(c)
}

/// The offset after the first newline from `from` on, looking no further than `CUT_WINDOW`.
fn cut_after(fd: c_int, from: u64, len: u64) -> Option<u64> {
    if from >= len || i64::try_from(from).is_err() {
        return None;
    }
    let mut buf = vec![0; 64 * 1024];
    let mut size = 4096;
    let mut at = from;
    let stop = from + (len - from).min(CUT_WINDOW);
    while at < stop {
        let part = &mut buf[..size.min((stop - at) as usize)];
        read_exact(fd, part, at)?;
        if let Some(i) = memchr::memchr(b'\n', part) {
            return Some(at + i as u64 + 1);
        }
        at += part.len() as u64;
        size = (size * 4).min(64 * 1024);
    }
    None
}

/// Cuts a file into `width` stripes that end with a line. Only the last one can be empty.
fn plan_cuts(fd: c_int, len: u64, width: u64) -> Option<Vec<u64>> {
    if !(2..=MAX_STRIPES).contains(&width) || len < width || i64::try_from(len).is_err() {
        return None;
    }
    let mut cuts = vec![0];
    for k in 1..width {
        let before = cuts[cuts.len() - 1];
        let cut = cut_after(fd, (len / width * k).max(before), len)?;
        cuts.push(cut);
    }
    cuts.push(len);
    Some(cuts)
}

/// Counts the stripes between `cuts` at the same time. `None` when one of them fails or the size
/// of the file changed.
fn count_cuts(fd: c_int, cuts: &[u64], len: u64, job: &Job, lines: bool) -> Option<Counts> {
    let (first, last) = (*cuts.first()?, *cuts.last()?);
    let inner = &cuts[..cuts.len() - 1];
    if lines && !(3..=MAX_STRIPES as usize + 1).contains(&cuts.len()) {
        return None;
    }
    if first != 0 || last != len || inner.windows(2).any(|c| c[1] <= c[0] || c[1] > len) {
        return None;
    }
    let mut total = Counts::new(job.enc);
    let parts: Vec<Option<Counts>> = std::thread::scope(|s| {
        let stripe = |c: &[u64]| {
            let range = (c[0], c[1]);
            move || count_stripe(fd, range, len, job, lines)
        };
        let workers: Vec<_> = cuts[1..].windows(2).map(|c| s.spawn(stripe(c))).collect();
        let first = stripe(&cuts[..2])();
        let rest = workers.into_iter().map(|h| h.join().ok().flatten());
        std::iter::once(first).chain(rest).collect()
    });
    for p in parts {
        total.add(&p?);
    }
    (trusted_len(fd) == Some(len)).then_some(total)
}

/// Lines and characters add up over any cut.
fn count_stripes(fd: c_int, len: u64, job: &Job, width: u64) -> Option<Counts> {
    let mut cuts: Vec<u64> = (0..width).map(|k| len / width * k).collect();
    cuts.push(len);
    count_cuts(fd, &cuts, len, job, false)
}

fn count_parallel(fd: c_int, len: u64, job: &Job, width: u64) -> Option<Counts> {
    let w = &job.wants;
    if w.only_lines() || (job.enc == Encoding::Utf8 && w.only_chars()) {
        return count_stripes(fd, len, job, width);
    }
    // Words and widths only add up over line ends.
    count_cuts(fd, &plan_cuts(fd, len, width)?, len, job, true)
}

#[cfg(test)]
mod bwc_tests;
