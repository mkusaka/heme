//! The operating system as `app` sees it. Tests replace it to inject faults.
use crate::startup;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Other,
}

pub struct Stat {
    pub kind: Kind,
    pub len: u64,
}

pub trait Fs {
    /// Closed when it is dropped.
    type Fd;
    fn open(&self, path: &Path) -> io::Result<Self::Fd>;
    /// Creates a file only its owner can read and write. Any existing entry is an error.
    fn create_new(&self, path: &Path) -> io::Result<Self::Fd>;
    fn stat(&self, fd: &Self::Fd) -> io::Result<Stat>;
    fn read(&self, fd: &Self::Fd, into: &mut [u8]) -> io::Result<usize>;
    fn read_at(&self, fd: &Self::Fd, at: u64, into: &mut [u8]) -> io::Result<usize>;
    fn write_all(&self, fd: &Self::Fd, bytes: &[u8]) -> io::Result<()>;
    /// Creates a directory only its owner can enter.
    fn create_dir(&self, path: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
    fn remove_dir(&self, path: &Path) -> io::Result<()>;
    fn temp_dir(&self) -> PathBuf;
    /// Process number and a number that varies between runs, for scratch names.
    fn temp_seed(&self) -> (u32, u64);
}

pub trait Stdio {
    fn read_in(&mut self, into: &mut [u8]) -> io::Result<usize>;
    fn write_out(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn eprintln(&mut self, line: &str);
}

pub struct SystemFs;

impl Fs for SystemFs {
    type Fd = File;

    fn open(&self, path: &Path) -> io::Result<File> {
        startup::check_path(path.as_os_str().as_bytes())?;
        File::open(path)
    }

    fn create_new(&self, path: &Path) -> io::Result<File> {
        let mut how = OpenOptions::new();
        how.read(true).write(true).create_new(true).mode(0o600);
        how.open(path)
    }

    fn stat(&self, fd: &File) -> io::Result<Stat> {
        let meta = fd.metadata()?;
        let kind = if meta.is_file() {
            Kind::File
        } else if meta.is_dir() {
            Kind::Dir
        } else {
            Kind::Other
        };
        Ok(Stat {
            kind,
            len: meta.len(),
        })
    }

    fn read(&self, mut fd: &File, into: &mut [u8]) -> io::Result<usize> {
        fd.read(into)
    }

    fn read_at(&self, fd: &File, at: u64, into: &mut [u8]) -> io::Result<usize> {
        FileExt::read_at(fd, into, at)
    }

    fn write_all(&self, mut fd: &File, bytes: &[u8]) -> io::Result<()> {
        Write::write_all(&mut fd, bytes)
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        DirBuilder::new().mode(0o700).create(path)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir(path)
    }

    fn temp_dir(&self) -> PathBuf {
        let dir = std::env::var_os("TMPDIR").filter(|d| !d.is_empty());
        dir.unwrap_or_else(|| "/tmp".into()).into()
    }

    fn temp_seed(&self) -> (u32, u64) {
        let now = std::time::UNIX_EPOCH.elapsed();
        (std::process::id(), now.map_or(0, |d| d.as_nanos() as u64))
    }
}

/// Unbuffered duplicates of the standard descriptors, made on first use.
#[derive(Default)]
pub struct SystemStdio {
    stdin: Option<File>,
    stdout: Option<File>,
}

impl Stdio for SystemStdio {
    fn read_in(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let file = match &mut self.stdin {
            Some(file) => file,
            none => {
                startup::check(0)?;
                none.insert(io::stdin().as_fd().try_clone_to_owned()?.into())
            }
        };
        file.read(into)
    }

    fn write_out(&mut self, bytes: &[u8]) -> io::Result<()> {
        let file = match &mut self.stdout {
            Some(file) => file,
            none => {
                startup::check(1)?;
                none.insert(io::stdout().as_fd().try_clone_to_owned()?.into())
            }
        };
        file.write_all(bytes)
    }

    fn eprintln(&mut self, line: &str) {
        // Nothing is left to tell anyone if stderr itself fails.
        let _ = writeln!(io::stderr(), "{line}");
    }
}
