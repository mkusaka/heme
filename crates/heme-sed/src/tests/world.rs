//! What the operating system looks like to a test: standard streams in memory, a private root
//! for all file names, and faults on request. Each thread has its own.
use std::cell::RefCell;
use std::io::{self, Error};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
pub enum WriteFault {
    None,
    BrokenPipe,
    /// Broken once more than this many bytes would have been written.
    BrokenAfter(usize),
    Full,
}

/// A step of an in-place edit.
#[derive(Clone, Copy)]
pub enum Step<'a> {
    Create(&'a Path),
    Write(&'a [u8]),
    Sync,
    Close,
    Rename(&'a Path, &'a Path),
    SyncDir(&'a Path),
    Remove(&'a Path),
}

#[derive(Clone, Copy, PartialEq)]
pub enum StepFault {
    None,
    Write,
    Sync,
    Close,
    /// Only this rename, counted from one.
    RenameAt(u64),
    /// This rename and all later ones.
    RenameFrom(u64),
    SyncDir(&'static str),
}

pub struct World {
    root: tempfile::TempDir,
    stdin: Vec<u8>,
    pos: usize,
    /// The sizes of the first reads.
    read_sizes: std::collections::VecDeque<usize>,
    pub reads: u64,
    pub out: Vec<u8>,
    pub write_sizes: Vec<usize>,
    pub err: Vec<u8>,
    pub posix: bool,
    pub fail_read: bool,
    pub fail_stderr: bool,
    pub fault: WriteFault,
    /// Standard output, and the watched file, at the time of each read.
    pub watch: Option<PathBuf>,
    pub snaps: Vec<String>,
    pub file_snaps: Vec<String>,
    pub step_fault: StepFault,
    renames: u64,
    /// The steps so far, one entry for successive writes.
    pub steps: Vec<String>,
    /// The same steps for `disk`.
    pub log: Vec<super::disk::Op>,
    pub modes: Vec<u32>,
    /// What `stat` says about every input file.
    pub stat_mode: Option<u32>,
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

/// Starts with an empty file system, no input, and a clean environment.
#[must_use]
pub fn enter() -> Guard {
    Guard(WORLD.replace(Some(World {
        root: tempfile::tempdir().unwrap(),
        stdin: vec![],
        pos: 0,
        read_sizes: [].into(),
        reads: 0,
        out: vec![],
        write_sizes: vec![],
        err: vec![],
        posix: false,
        fail_read: false,
        fail_stderr: false,
        fault: WriteFault::None,
        watch: None,
        snaps: vec![],
        file_snaps: vec![],
        step_fault: StepFault::None,
        renames: 0,
        steps: vec![],
        log: vec![],
        modes: vec![],
        stat_mode: None,
    })))
}

pub fn with<T>(f: impl FnOnce(&mut World) -> T) -> T {
    WORLD.with_borrow_mut(|w| f(w.as_mut().expect("no world was entered")))
}

impl World {
    /// New standard streams; the files stay. Reads return `sizes` bytes, then what fits.
    pub fn streams(&mut self, stdin: &[u8], sizes: &[usize]) {
        self.stdin = stdin.to_vec();
        self.pos = 0;
        self.read_sizes = sizes.iter().copied().collect();
        self.reads = 0;
        self.out.clear();
        self.err.clear();
        self.write_sizes.clear();
        self.snaps.clear();
        self.file_snaps.clear();
    }

    /// Forgets the steps so far.
    pub fn restart_steps(&mut self) {
        self.steps.clear();
        self.renames = 0;
    }

    pub fn path(&self, name: &Path) -> PathBuf {
        let name = name.strip_prefix("/").unwrap_or(name);
        let mut p = self.root.path().join(name);
        // `join` drops the trailing slash that makes a file name invalid.
        if name.as_os_str().as_encoded_bytes().ends_with(b"/") {
            p.push("");
        }
        p
    }
}

// ---- The other side of `sys` ----

pub fn is_active() -> bool {
    WORLD.with_borrow(Option::is_some)
}

pub fn path(name: &Path) -> PathBuf {
    if name.starts_with("/dev") || name.starts_with(std::env::temp_dir()) {
        return name.into();
    }
    with(|w| w.path(name))
}

pub fn posixly_correct() -> bool {
    with(|w| w.posix)
}

pub fn read_stdin(buf: &mut [u8]) -> io::Result<usize> {
    with(|w| {
        if w.fail_read {
            return Err(Error::from_raw_os_error(libc::EIO));
        }
        w.reads += 1;
        w.snaps.push(String::from_utf8_lossy(&w.out).into());
        let file = w.watch.as_ref().and_then(|p| std::fs::read(p).ok());
        let file = file.unwrap_or_default();
        w.file_snaps.push(String::from_utf8_lossy(&file).into());
        let rest = &w.stdin[w.pos..];
        let size = w.read_sizes.pop_front().unwrap_or(4096);
        let n = rest.len().min(size).min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        w.pos += n;
        Ok(n)
    })
}

pub fn write_stdout(data: &[u8]) -> io::Result<()> {
    with(|w| {
        w.write_sizes.push(data.len());
        let error = match w.fault {
            WriteFault::None => 0,
            WriteFault::BrokenAfter(limit) if w.out.len() + data.len() <= limit => 0,
            WriteFault::BrokenPipe | WriteFault::BrokenAfter(_) => libc::EPIPE,
            WriteFault::Full => libc::ENOSPC,
        };
        if error != 0 {
            return Err(Error::from_raw_os_error(error));
        }
        w.out.extend_from_slice(data);
        Ok(())
    })
}

pub fn write_stderr(data: &[u8]) -> io::Result<()> {
    with(|w| {
        if w.fail_stderr {
            return Err(Error::from_raw_os_error(libc::ENOSPC));
        }
        w.err.extend_from_slice(data);
        Ok(())
    })
}

pub fn warn(message: &str) {
    with(|w| {
        w.err
            .extend_from_slice(format!("hsed: {message}\n").as_bytes())
    });
}

pub fn stat_mode() -> Option<u32> {
    is_active().then(|| with(|w| w.stat_mode)).flatten()
}

pub fn note_chmod(mode: u32) {
    if is_active() {
        with(|w| w.modes.push(mode));
    }
}

pub fn step(s: Step) -> io::Result<()> {
    if !is_active() {
        return Ok(());
    }
    with(|w| {
        w.log.push(s.into());
        let (name, fault) = match s {
            Step::Create(_) | Step::Remove(_) => return Ok(()),
            Step::Write(_) => ("write".into(), w.step_fault == StepFault::Write),
            Step::Sync => ("sync:stable".into(), w.step_fault == StepFault::Sync),
            Step::Close => ("close".into(), w.step_fault == StepFault::Close),
            Step::Rename(..) => {
                w.renames += 1;
                let fault = match w.step_fault {
                    StepFault::RenameAt(n) => w.renames == n,
                    StepFault::RenameFrom(n) => w.renames >= n,
                    _ => false,
                };
                ("rename".into(), fault)
            }
            Step::SyncDir(d) => {
                let fault = matches!(w.step_fault, StepFault::SyncDir(t) if Path::new(t) == d);
                (format!("sync_dir:{}", d.display()), fault)
            }
        };
        if name != "write" || w.steps.last().is_none_or(|s| s != "write") {
            w.steps.push(name);
        }
        if fault {
            return Err(Error::from_raw_os_error(libc::EIO));
        }
        Ok(())
    })
}
