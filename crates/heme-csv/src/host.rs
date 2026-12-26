//! The outside world: standard streams, files, and what needs threads. Tests
//! replace parts of it.
use crate::fault::Res;
use crate::index::{self, Stamp};
use crate::ops::parallel::{self, FoundRows};
use crate::ops::stream::StreamState;
use crate::sys::check_open;
use csv::Options;
use heme_csv as csv;
use std::fs::File;
use std::io::{self, IsTerminal, Read, Write};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;
use std::os::unix::fs::FileExt;
use std::path::Path;

/// What `index --jobs` works on.
pub struct IndexJob<'a> {
    pub file: &'a File,
    pub opts: &'a Options,
    /// Where the first data record starts.
    pub from: usize,
    /// How many fields a record usually has.
    pub width: usize,
    pub jobs: usize,
    pub stride: usize,
}

pub trait Host {
    fn read_in(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    fn write_out(&mut self, bytes: &[u8]) -> io::Result<()>;
    fn write_err(&mut self, text: &str);
    fn is_tty(&self) -> bool;

    fn open(&self, path: &Path) -> io::Result<File> {
        File::open(path)
    }

    fn read_at(&self, file: &File, buf: &mut [u8], at: usize) -> io::Result<usize> {
        file.read_at(buf, at as u64)
    }

    /// Finishes `count` or `stats` on several threads. False leaves `st` as is.
    fn reduce(&mut self, file: &File, path: &Path, st: &mut StreamState) -> bool {
        parallel::reduce_file(file, path, st)
    }

    /// Builds the checkpoints of an index on several threads.
    fn index_rows(&self, job: &IndexJob) -> FoundRows {
        parallel::index_rows(job)
    }

    /// The change time and inode of a file, if they can be trusted.
    fn stamp(&self, file: &File) -> Option<Stamp> {
        index::source_stamp(file)
    }
}

pub struct System;

/// A standard stream that this handle must not close.
fn standard(fd: i32) -> io::Result<ManuallyDrop<File>> {
    check_open(fd)?;
    // SAFETY: the Rust runtime guarantees that descriptors 0 to 2 are open, and
    // `ManuallyDrop` keeps this handle from closing one.
    Ok(ManuallyDrop::new(unsafe { File::from_raw_fd(fd) }))
}

impl Host for System {
    fn read_in(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        standard(0)?.read(buf)
    }

    fn write_out(&mut self, bytes: &[u8]) -> io::Result<()> {
        standard(1)?.write_all(bytes)
    }

    fn write_err(&mut self, text: &str) {
        eprintln!("{text}");
    }

    fn is_tty(&self) -> bool {
        io::stdin().is_terminal()
    }
}

/// Repeats `read` while signals interrupt it.
pub fn retry(mut read: impl FnMut() -> io::Result<usize>) -> io::Result<usize> {
    loop {
        match read() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            other => return other,
        }
    }
}

/// Fills `buf` from `at` on. False if the file ends too early.
pub fn read_exact_at(
    host: &(impl Host + ?Sized),
    file: &File,
    buf: &mut [u8],
    at: usize,
) -> Res<bool> {
    let mut done = 0;
    while done < buf.len() {
        let got = retry(|| host.read_at(file, &mut buf[done..], at + done))
            .map_err(crate::fault::io("<file>"))?;
        if got == 0 {
            return Ok(false);
        }
        done += got;
    }
    Ok(true)
}
