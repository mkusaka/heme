//! What the operating system looks like to a test: standard streams in memory, and files that
//! change or fail at chosen moments. Each thread has its own.
use std::cell::RefCell;
use std::ffi::c_int;
use std::path::PathBuf;

/// What happens to standard output.
#[derive(Clone, Copy, PartialEq)]
pub enum Stdout {
    Capture,
    Null,
    BrokenPipe,
    Full,
}

/// What goes on behind the back of an in-place edit.
pub enum Trick {
    None,
    SpecialDevice,
    ZeroInode,
    FailClose,
    /// Moves the second file over the first before the path is looked at.
    SwapBeforeStat(PathBuf, PathBuf),
    /// Points the link elsewhere before it is resolved.
    RetargetOnResolve(PathBuf, PathBuf),
    /// Points the link elsewhere once the file is read.
    RetargetAfterRead(PathBuf, PathBuf),
    /// Moves the second file over the first once the file is read.
    ReplaceAfterRead(PathBuf, PathBuf),
    /// Turns the link into another name of its target once the file is read.
    HardLinkAfterRead(PathBuf, PathBuf),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mapping {
    Real,
    /// Nothing can be mapped, or the mapping is empty; both look the same from outside.
    None,
}

pub struct World {
    stdout: Stdout,
    stdin: Vec<u8>,
    pos: usize,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    trick: Trick,
    mapping: Mapping,
    read_eof: bool,
    fds: Vec<(c_int, u64)>,
    /// The flags of the last file that was opened.
    pub flags: Option<c_int>,
    pub opens: u64,
    pub maps: u64,
    pub reads: u64,
    pub fstats: u64,
    /// The files made to replace another.
    pub writes: u64,
    /// How many files were open when the path was looked at again.
    pub open_at_check: Option<usize>,
}

thread_local! {
    static WORLD: RefCell<Option<World>> = const { RefCell::new(None) };
}

/// Puts the previous world back when dropped.
pub struct Guard(Option<World>);

impl Drop for Guard {
    fn drop(&mut self) {
        WORLD.set(self.0.take());
    }
}

/// A new world with empty standard input.
pub fn enter(stdout: Stdout) -> Guard {
    Guard(WORLD.replace(Some(World {
        stdout,
        stdin: Vec::new(),
        pos: 0,
        out: Vec::new(),
        err: Vec::new(),
        trick: Trick::None,
        mapping: Mapping::Real,
        read_eof: false,
        fds: Vec::new(),
        flags: None,
        opens: 0,
        maps: 0,
        reads: 0,
        fstats: 0,
        writes: 0,
        open_at_check: None,
    })))
}

pub fn with<T>(f: impl FnOnce(&mut World) -> T) -> T {
    WORLD.with_borrow_mut(|w| f(w.as_mut().expect("a world")))
}

fn maybe<T: Default>(f: impl FnOnce(&mut World) -> T) -> T {
    WORLD.with_borrow_mut(|w| w.as_mut().map(f).unwrap_or_default())
}

/// Adds to standard input.
pub fn feed(text: impl AsRef<[u8]>) {
    with(|w| w.stdin.extend_from_slice(text.as_ref()));
}

pub fn stdin_left() -> usize {
    with(|w| w.stdin.len() - w.pos)
}

/// The next run gets this trick, and all counts start again.
pub fn reset(trick: Trick, mapping: Mapping) {
    with(|w| {
        w.trick = trick;
        w.mapping = mapping;
        w.read_eof = false;
        w.fds.clear();
        w.flags = None;
        (w.opens, w.maps, w.reads, w.fstats, w.writes) = (0, 0, 0, 0, 0);
        w.open_at_check = None;
    });
}

/// How many of the files opened since the last reset are still open.
pub fn open_files() -> usize {
    with(|w| w.live())
}

impl World {
    fn live(&self) -> usize {
        let is_open = |(fd, ino): &&(c_int, u64)| inode(*fd) == Some(*ino);
        self.fds.iter().filter(is_open).count()
    }
}

fn inode(fd: c_int) -> Option<u64> {
    let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `st` is writable and only read after success.
    unsafe { (libc::fstat(fd, st.as_mut_ptr()) == 0).then(|| st.assume_init().st_ino) }
}

// What `sys` asks.

pub fn write(fd: c_int, data: &[u8]) -> Option<Result<(), i32>> {
    maybe(|w| match fd {
        1 => Some(match w.stdout {
            Stdout::Capture => {
                w.out.extend_from_slice(data);
                Ok(())
            }
            Stdout::Null => Ok(()),
            Stdout::BrokenPipe => Err(libc::EPIPE),
            Stdout::Full => Err(libc::ENOSPC),
        }),
        2 => {
            w.err.extend_from_slice(data);
            Some(Ok(()))
        }
        _ => None,
    })
}

pub fn read(fd: c_int, buf: &mut [u8]) -> Option<Result<usize, i32>> {
    maybe(|w| {
        if fd == 0 {
            let n = buf.len().min(w.stdin.len() - w.pos);
            buf[..n].copy_from_slice(&w.stdin[w.pos..w.pos + n]);
            w.pos += n;
            return Some(Ok(n));
        }
        w.reads += 1;
        // SAFETY: the pointer and length describe the writable slice `buf`.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            return Some(Err(crate::sys::errno()));
        }
        if n == 0 {
            w.read_eof = true;
            match std::mem::replace(&mut w.trick, Trick::None) {
                Trick::RetargetAfterRead(link, to) => relink(&link, &to),
                Trick::ReplaceAfterRead(file, by) => std::fs::rename(by, file).unwrap(),
                Trick::HardLinkAfterRead(link, to) => {
                    std::fs::remove_file(&link).unwrap();
                    std::fs::hard_link(to, link).unwrap();
                }
                other => w.trick = other,
            }
        }
        Some(Ok(n as usize))
    })
}

/// Replaces `link` by a link to `to`.
pub fn relink(link: &std::path::Path, to: &std::path::Path) {
    std::fs::remove_file(link).unwrap();
    std::os::unix::fs::symlink(to, link).unwrap();
}

pub fn fstat(st: &mut libc::stat) {
    maybe(|w| {
        w.fstats += 1;
        match w.trick {
            Trick::SpecialDevice => st.st_mode = st.st_mode & !libc::S_IFMT | libc::S_IFCHR,
            Trick::ZeroInode => st.st_ino = 0,
            _ => {}
        }
    });
}

pub fn before_stat(follow: bool) {
    maybe(|w| {
        if follow {
            return;
        }
        if w.read_eof && w.open_at_check.is_none() {
            w.open_at_check = Some(w.live());
        }
        if let Trick::SwapBeforeStat(file, by) = &w.trick {
            std::fs::rename(by, file).unwrap();
            w.trick = Trick::None;
        }
    });
}

pub fn before_resolve() {
    maybe(|w| {
        if let Trick::RetargetOnResolve(link, to) = &w.trick {
            relink(link, to);
            w.trick = Trick::None;
        }
    });
}

pub fn opened(fd: c_int, flags: c_int) {
    maybe(|w| {
        w.opens += 1;
        w.flags = Some(flags);
        w.writes += u64::from(flags & libc::O_CREAT != 0);
        w.fds.retain(|f| f.0 != fd);
        w.fds.push((fd, inode(fd).unwrap()));
    });
}

/// What `close` reports after it closed the file.
pub fn closed() -> Result<(), i32> {
    let fails = maybe(|w| matches!(w.trick, Trick::FailClose));
    if fails { Err(libc::EINVAL) } else { Ok(()) }
}

pub fn may_map() -> bool {
    WORLD.with_borrow_mut(|w| {
        w.as_mut().is_none_or(|w| {
            w.maps += 1;
            w.mapping == Mapping::Real
        })
    })
}
