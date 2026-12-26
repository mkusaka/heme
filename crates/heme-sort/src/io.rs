//! Input opening, buffered output and temporary files.
use crate::cli::{Fault, Options, Res, shown};
use crate::{stdio, sys};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const BUFFER: usize = 1 << 18;

/// The operating system's text for `e`, without Rust's numeric suffix.
pub fn reason(e: &std::io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error") {
        Some(at) => text[..at].to_string(),
        None => text,
    }
}

fn io<T>(msg: String) -> Res<T> {
    Err(Fault::Io(msg))
}

pub fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

pub enum Input {
    Stdin,
    File(File),
}

impl Input {
    pub fn open(path: &Path) -> std::io::Result<Input> {
        Ok(if is_stdin(path) {
            Input::Stdin
        } else {
            Input::File(File::open(path)?)
        })
    }

    /// Reads up to `max` more bytes onto `buf`; zero means the end of input.
    pub fn read(&mut self, buf: &mut Vec<u8>, max: usize) -> Res<usize> {
        let len = buf.len();
        buf.resize(len + max, 0);
        let got = loop {
            sys::check_signals()?;
            let res = match self {
                Input::Stdin => sys::check_open(0).and_then(|()| stdio::read(&mut buf[len..])),
                Input::File(f) => f.read(&mut buf[len..]),
            };
            match res {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                other => break other,
            }
        };
        buf.truncate(len + *got.as_ref().unwrap_or(&0));
        got.or_else(|_| {
            io(match self {
                Input::Stdin => "read failed on standard input".into(),
                Input::File(_) => "read failed".into(),
            })
        })
    }
}

enum Dest {
    Stdout,
    /// `-o` is not opened, and so not truncated, before the first write.
    Pending(PathBuf),
    File(File),
}

pub struct Sink {
    buf: Vec<u8>,
    dest: Dest,
}

impl Sink {
    pub fn stdout() -> Sink {
        Sink::to(Dest::Stdout)
    }

    pub fn output(o: &Options) -> Sink {
        match &o.output {
            Some(path) => Sink::to(Dest::Pending(path.clone())),
            None => Sink::stdout(),
        }
    }

    pub fn file(path: &Path) -> Sink {
        Sink::to(Dest::Pending(path.into()))
    }

    fn to(dest: Dest) -> Sink {
        Sink { buf: vec![], dest }
    }

    #[inline]
    pub fn write(&mut self, data: &[u8]) -> Res<()> {
        if self.buf.len() + data.len() > BUFFER {
            self.flush()?;
            if data.len() >= BUFFER {
                return self.raw(data);
            }
        }
        if self.buf.capacity() == 0 {
            self.buf.reserve_exact(BUFFER);
        }
        self.buf.extend_from_slice(data);
        Ok(())
    }

    /// Writes a buffer that is large already.
    pub fn write_direct(&mut self, data: &[u8]) -> Res<()> {
        self.flush()?;
        if data.is_empty() {
            Ok(())
        } else {
            self.raw(data)
        }
    }

    /// Writes the record `data[lo..hi]` with its delimiter.
    #[inline]
    pub fn write_line(&mut self, data: &[u8], lo: usize, hi: usize, delim: u8) -> Res<()> {
        if hi < data.len() {
            return self.write(&data[lo..=hi]);
        }
        self.write(&data[lo..hi])?;
        self.write(&[delim])
    }

    fn raw(&mut self, data: &[u8]) -> Res<()> {
        let (res, what) = match &mut self.dest {
            Dest::Stdout => (
                sys::check_open(1).and_then(|()| stdio::write(data)),
                "to standard output",
            ),
            Dest::File(f) => (f.write_all(data), "output"),
            Dest::Pending(path) => {
                let mut f = File::create(&*path)
                    .or_else(|e| io(format!("open failed: {}: {}", shown(&*path), reason(&e))))?;
                let res = f.write_all(data);
                self.dest = Dest::File(f);
                (res, "output")
            }
        };
        match res {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::BrokenPipe => Err(Fault::BrokenPipe),
            Err(e) => io(format!("cannot write {what} ({})", reason(&e))),
        }
    }

    fn flush(&mut self) -> Res<()> {
        if !self.buf.is_empty() {
            let buf = std::mem::take(&mut self.buf);
            self.raw(&buf)?;
            self.buf = buf;
            self.buf.clear();
        }
        Ok(())
    }

    /// Flushes, and creates `-o` even when nothing was written.
    pub fn finish(mut self) -> Res<()> {
        self.flush()?;
        if matches!(self.dest, Dest::Pending(_)) {
            self.raw(&[])?;
        }
        Ok(())
    }
}

/// Temporary files, removed on drop. Several `-T` directories take turns.
pub struct Temps {
    dirs: Vec<PathBuf>,
    /// How many files were created so far.
    pub serial: usize,
    live: Vec<PathBuf>,
}

impl Temps {
    pub fn new(o: &Options) -> Temps {
        let mut dirs = o.temp_dirs.clone();
        if dirs.is_empty() {
            let env = std::env::var_os("TMPDIR").filter(|d| !d.is_empty());
            dirs.push(env.map_or_else(|| "/tmp".into(), PathBuf::from));
        }
        Temps {
            dirs,
            serial: 0,
            live: vec![],
        }
    }

    pub fn create(&mut self) -> Res<(PathBuf, Sink)> {
        let dir = &self.dirs[self.serial % self.dirs.len()];
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!(".hsort-tmp-{}-{nanos}-{}", std::process::id(), self.serial);
        let path = dir.join(name);
        self.serial += 1;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .or_else(|_| io(format!("cannot create temporary file {}", shown(&path))))?;
        self.live.push(path.clone());
        Ok((path, Sink::to(Dest::File(file))))
    }

    /// Removes `path` if it is one of ours.
    pub fn remove(&mut self, path: &Path) {
        if let Some(i) = self.live.iter().position(|p| p == path) {
            // A leftover temporary is not worth failing the sort for.
            let _ = std::fs::remove_file(self.live.swap_remove(i));
        }
    }
}

impl Drop for Temps {
    fn drop(&mut self) {
        for path in &self.live {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Whether writing `-o` would overwrite an input.
pub fn output_is_input(o: &Options) -> bool {
    let Some(out) = &o.output else {
        return false;
    };
    let id = |path: &Path| {
        let meta = if is_stdin(path) {
            stdio::standard(0).metadata()
        } else {
            std::fs::metadata(path)
        };
        meta.ok().map(|m| (m.dev(), m.ino()))
    };
    let Some(target) = std::fs::metadata(out).ok().map(|m| (m.dev(), m.ino())) else {
        return false;
    };
    let same = |path: &Path| id(path) == Some(target);
    if o.files.is_empty() {
        same(Path::new("-"))
    } else {
        o.files.iter().any(|f| same(f))
    }
}
