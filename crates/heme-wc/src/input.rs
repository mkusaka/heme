//! Opening, sizing and reading inputs, in parallel for large regular files.
use crate::count::{Counts, Encoding, Wants, Widths, incomplete_tail, scan};
use crate::sys;
use std::ffi::{CString, c_int};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

/// The size of one read: larger than the pipe buffer, small enough to stay in the L2 cache.
const READ: usize = 256 * 1024;
/// Smallest file worth starting threads for.
const PARALLEL_MIN: u64 = 8 * 1024 * 1024;
const MAX_WORKERS: u64 = 8;
/// How far to look for a line end when cutting a file; longer lines are counted sequentially.
const CUT_WINDOW: u64 = 256 * 1024;

/// What `stat` says about an input. It decides the column width before anything is read.
#[derive(Clone, Copy, Default)]
pub struct Size {
    pub known: bool,
    pub regular: bool,
    pub len: u64,
}

pub struct Job<'a> {
    pub wants: Wants,
    pub enc: Encoding,
    pub widths: &'a Widths,
}

impl Job<'_> {
    /// Whether the size of a regular file answers the question.
    pub fn size_is_enough(&self) -> bool {
        let w = &self.wants;
        !w.lines
            && !w.words
            && !w.max_line
            && (w.bytes || w.chars)
            && (self.enc == Encoding::Single || !w.chars)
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

/// The size of a regular file when it can be believed. Linux pseudo files claim a size they do
/// not have, always with no blocks allocated, so those are read.
fn trusted_len(fd: c_int) -> Option<u64> {
    let st = fstat(fd)?;
    let s = describe(&st);
    (s.regular && (!cfg!(target_os = "linux") || st.st_blocks > 0)).then_some(s.len)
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
    let raw = fd.as_raw_fd();
    match trusted_len(raw) {
        Some(len) if job.size_is_enough() && len > 0 => return Ok(Counts::from_size(len, job.enc)),
        Some(len) if len >= PARALLEL_MIN => {
            if let Some(c) = count_parallel(raw, len, job) {
                return Ok(c);
            }
        }
        _ => {}
    }
    count_stream(raw, job, buf)
}

/// Counts standard input from its current offset. A size-only count still moves the offset to the
/// end, so the next command sharing the descriptor sees it consumed.
pub fn count_stdin(job: &Job, buf: &mut Vec<u8>) -> Result<Counts, i32> {
    if job.size_is_enough() && trusted_len(0).is_some() {
        // SAFETY: lseek only moves the offset of standard input.
        let (now, end) = unsafe {
            let now = libc::lseek(0, 0, libc::SEEK_CUR);
            (
                now,
                if now >= 0 {
                    libc::lseek(0, 0, libc::SEEK_END)
                } else {
                    -1
                },
            )
        };
        if now >= 0 && end > now {
            return Ok(Counts::from_size((end - now) as u64, job.enc));
        }
        if now >= 0 && end >= 0 {
            // Already at or past the end; put the offset back and let read report it.
            // SAFETY: as above.
            unsafe { libc::lseek(0, now, libc::SEEK_SET) };
        }
    }
    count_stream(0, job, buf)
}

fn read(fd: c_int, buf: &mut [u8], at: Option<u64>) -> Result<usize, i32> {
    loop {
        let (p, len) = (buf.as_mut_ptr().cast(), buf.len());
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

/// Feeds chunks to `scan`, moving an unfinished UTF-8 sequence to the next chunk.
struct Feeder {
    counts: Counts,
    held: usize,
}

impl Feeder {
    fn chunk(&mut self, buf: &mut [u8], got: usize, job: &Job) {
        let filled = self.held + got;
        let keep = match job.enc {
            Encoding::Utf8 => incomplete_tail(&buf[..filled]),
            Encoding::Single => 0,
        };
        scan(
            &mut self.counts,
            &buf[..filled - keep],
            job.wants,
            job.enc,
            job.widths,
        );
        buf.copy_within(filled - keep..filled, 0);
        self.held = keep;
    }
    fn finish(mut self, buf: &[u8], job: &Job) -> Counts {
        scan(
            &mut self.counts,
            &buf[..self.held],
            job.wants,
            job.enc,
            job.widths,
        );
        self.counts.finish();
        self.counts
    }
}

fn count_stream(fd: c_int, job: &Job, buf: &mut Vec<u8>) -> Result<Counts, i32> {
    buf.resize(READ + 8, 0);
    let mut f = Feeder {
        counts: Counts::default(),
        held: 0,
    };
    loop {
        let at = f.held;
        let got = read(fd, &mut buf[at..at + READ], None)?;
        if got == 0 {
            return Ok(f.finish(buf, job));
        }
        f.chunk(buf, got, job);
    }
}

/// `None` when the file changed size or could not be read; the caller then streams it.
fn count_range(fd: c_int, from: u64, to: u64, job: &Job) -> Option<Counts> {
    let mut buf = vec![0; READ + 8];
    let mut f = Feeder {
        counts: Counts::default(),
        held: 0,
    };
    let mut at = from;
    while at < to {
        let want = (to - at).min(READ as u64) as usize;
        let held = f.held;
        let got = read(fd, &mut buf[held..held + want], Some(at)).ok()?;
        if got == 0 {
            return None;
        }
        f.chunk(&mut buf, got, job);
        at += got as u64;
    }
    Some(f.finish(&buf, job))
}

/// The offset after the first newline at or after `from`: no word, line or character crosses it.
fn cut_after(fd: c_int, from: u64) -> Option<u64> {
    let mut buf = vec![0; 16 * 1024];
    let mut at = from;
    while at < from + CUT_WINDOW {
        let got = read(fd, &mut buf, Some(at)).ok()?;
        if got == 0 {
            return None;
        }
        if let Some(i) = memchr::memchr(b'\n', &buf[..got]) {
            return Some(at + i as u64 + 1);
        }
        at += got as u64;
    }
    None
}

fn count_parallel(fd: c_int, len: u64, job: &Job) -> Option<Counts> {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    let workers = cpus.min(MAX_WORKERS).min(len / (PARALLEL_MIN / 4));
    if workers < 2 {
        return None;
    }
    let w = &job.wants;
    // Newlines alone can be counted across any cut.
    let any_cut = !w.words && !w.max_line && (!w.chars || job.enc == Encoding::Single);
    let mut cuts = vec![0];
    for k in 1..workers {
        let at = len / workers * k;
        let cut = if any_cut { at } else { cut_after(fd, at)? };
        if cut > cuts[cuts.len() - 1] && cut < len {
            cuts.push(cut);
        }
    }
    cuts.push(len);
    let mut total = Counts::default();
    let parts: Vec<Option<Counts>> = std::thread::scope(|s| {
        let hs: Vec<_> = cuts
            .windows(2)
            .map(|c| s.spawn(move || count_range(fd, c[0], c[1], job)))
            .collect();
        hs.into_iter().map(|h| h.join().ok().flatten()).collect()
    });
    for p in parts {
        total.add(&p?);
    }
    (trusted_len(fd) == Some(len)).then_some(total)
}
