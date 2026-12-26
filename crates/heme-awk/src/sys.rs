//! Access to the operating system.
//!
//! Everything the interpreter does outside its own memory goes through here, so that unit
//! tests can run whole programs without touching the real files, streams and environment.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io;
use std::process::{Child, Command, ExitStatus};

#[cfg(not(test))]
pub use real::*;
#[cfg(test)]
pub use test::*;

#[cfg_attr(test, allow(dead_code))]
mod real {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    /// Writes once.
    pub fn write(fd: i32, b: &[u8]) -> io::Result<usize> {
        // SAFETY: `b` is valid for reads of `b.len()` bytes.
        let n = unsafe { libc::write(fd, b.as_ptr().cast(), b.len()) };
        usize::try_from(n).map_err(|_| io::Error::last_os_error())
    }

    /// Reads once into the room at the end of `buf`, at most `max` bytes. The interpreter
    /// buffers by itself and must not read more than one chunk of standard input ahead of a
    /// child process sharing the descriptor.
    pub fn read(fd: i32, buf: &mut Vec<u8>, max: usize) -> io::Result<usize> {
        let room = buf.spare_capacity_mut();
        let max = max.min(room.len());
        // SAFETY: `room` is valid for writes of `max` bytes.
        let n = unsafe { libc::read(fd, room.as_mut_ptr().cast(), max) };
        let n = usize::try_from(n).map_err(|_| io::Error::last_os_error())?;
        // SAFETY: the system has written `n` bytes after the length, within the capacity.
        unsafe { buf.set_len(buf.len() + n) };
        Ok(n)
    }

    pub fn open(path: &[u8]) -> io::Result<File> {
        File::open(OsStr::from_bytes(path))
    }

    pub fn open_with(how: &OpenOptions, path: &[u8]) -> io::Result<File> {
        how.open(OsStr::from_bytes(path))
    }

    pub fn write_file(f: &mut File, b: &[u8]) -> io::Result<()> {
        io::Write::write_all(f, b)
    }

    pub fn spawn(c: &mut Command) -> io::Result<Child> {
        c.spawn()
    }

    pub fn run(c: &mut Command) -> io::Result<ExitStatus> {
        c.status()
    }

    pub fn var(name: &str) -> Option<OsString> {
        std::env::var_os(name)
    }

    pub fn vars() -> Vec<(OsString, OsString)> {
        std::env::vars_os().collect()
    }
}

/// Stand-ins for unit tests, one set per thread. Files live in a directory of their own
/// when `World::root` is set.
#[cfg(test)]
mod test {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use super::*;

    #[derive(Default)]
    pub struct World {
        pub stdin: Vec<Vec<u8>>,
        /// Number of the read that fails.
        pub bad_read: Option<usize>,
        pub reads: usize,
        pub stdout: Vec<u8>,
        pub stderr: Vec<u8>,
        pub root: Option<PathBuf>,
        pub env: Vec<(OsString, OsString)>,
        /// File writes that will fail.
        pub bad_writes: usize,
        /// Commands run; otherwise starting one fails.
        pub processes: bool,
    }

    thread_local! {
        static WORLD: RefCell<World> = RefCell::default();
    }

    pub fn with<T>(f: impl FnOnce(&mut World) -> T) -> T {
        WORLD.with_borrow_mut(f)
    }

    fn io_error() -> io::Error {
        io::Error::from_raw_os_error(libc::EIO)
    }

    pub fn write(fd: i32, b: &[u8]) -> io::Result<usize> {
        with(|w| {
            let out = if fd == 1 {
                &mut w.stdout
            } else {
                &mut w.stderr
            };
            out.extend_from_slice(b);
        });
        Ok(b.len())
    }

    /// Returns one chunk of the prepared input at a time.
    pub fn read(fd: i32, buf: &mut Vec<u8>, max: usize) -> io::Result<usize> {
        if fd != 0 {
            return real::read(fd, buf, max);
        }
        let max = max.min(buf.capacity() - buf.len());
        with(|w| {
            w.reads += 1;
            if w.bad_read == Some(w.reads - 1) {
                return Err(io_error());
            }
            let Some(chunk) = w.stdin.first_mut() else {
                return Ok(0);
            };
            let n = chunk.len().min(max);
            buf.extend_from_slice(&chunk[..n]);
            chunk.drain(..n);
            if chunk.is_empty() {
                w.stdin.remove(0);
            }
            Ok(n)
        })
    }

    fn place(path: &[u8]) -> Vec<u8> {
        use std::os::unix::ffi::OsStrExt;
        with(|w| match &w.root {
            Some(root) if !path.starts_with(b"/dev/") => {
                [root.as_os_str().as_bytes(), b"/", path].concat()
            }
            _ => path.to_vec(),
        })
    }

    pub fn open(path: &[u8]) -> io::Result<File> {
        real::open(&place(path))
    }

    pub fn open_with(how: &OpenOptions, path: &[u8]) -> io::Result<File> {
        real::open_with(how, &place(path))
    }

    pub fn write_file(f: &mut File, b: &[u8]) -> io::Result<()> {
        let bad = with(|w| {
            let bad = w.bad_writes > 0;
            w.bad_writes -= usize::from(bad);
            bad
        });
        if bad {
            return Err(io_error());
        }
        real::write_file(f, b)
    }

    fn may_start() -> io::Result<()> {
        if with(|w| w.processes) {
            Ok(())
        } else {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }

    pub fn spawn(c: &mut Command) -> io::Result<Child> {
        may_start()?;
        real::spawn(c)
    }

    pub fn run(c: &mut Command) -> io::Result<ExitStatus> {
        may_start()?;
        real::run(c)
    }

    pub fn var(name: &str) -> Option<OsString> {
        with(|w| w.env.iter().find(|v| v.0 == name).map(|v| v.1.clone()))
    }

    pub fn vars() -> Vec<(OsString, OsString)> {
        with(|w| w.env.clone())
    }
}
