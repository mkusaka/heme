//! Reading, streaming and replaying one document.
use crate::cli::{self, Action, Args};
use crate::sys::{Fs, Kind, Stdio};
use heme_md::{Flavor, Options, Renderer, is_utf8};
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Read size, and the amount of withheld output that triggers indexing and replay.
pub const READ_CHUNK: usize = 65_536;

#[derive(Debug)]
pub enum Failure {
    /// The reader of stdout went away, which is not an error.
    ClosedOutput,
    Io {
        path: String,
        error: io::Error,
    },
    Malformed,
}

fn at_path(path: impl AsRef<OsStr>) -> impl Fn(io::Error) -> Failure {
    move |error| Failure::Io {
        path: cli::display(path.as_ref().as_bytes()),
        error,
    }
}

/// The OS message for an error, without Rust's error number suffix.
fn message(e: &io::Error) -> String {
    let text = match e.kind() {
        io::ErrorKind::UnexpectedEof => return "Unexpected end of file".into(),
        _ => e.to_string(),
    };
    match text.rfind(" (os error ") {
        Some(k) => text[..k].to_owned(),
        None => text,
    }
}

fn write_stdout(io: &mut impl Stdio, text: &[u8]) -> Result<(), Failure> {
    io.write_out(text).map_err(|e| match e.kind() {
        io::ErrorKind::BrokenPipe => Failure::ClosedOutput,
        _ => at_path("<stdout>")(e),
    })
}

pub fn renderer(a: &Args) -> Renderer {
    if a.html {
        Renderer::html(Options {
            flavor: a.flavor,
            unsafe_html: a.unsafe_html,
            heading_ids: a.flavor == Flavor::Document,
        })
    } else {
        Renderer::ansi(a.width, a.flavor)
    }
}

/// Bytes read but not accepted yet: between reads, at most the start of one split scalar.
pub struct Raw {
    buf: Vec<u8>,
    len: usize,
}

impl Raw {
    pub fn new() -> Self {
        Raw {
            buf: vec![0; READ_CHUNK],
            len: 0,
        }
    }

    pub fn view(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    /// Appends what `read` puts into the free space and returns its size.
    pub fn fill(&mut self, read: impl FnOnce(&mut [u8]) -> io::Result<usize>) -> io::Result<usize> {
        let n = read(&mut self.buf[self.len..])?;
        self.len += n;
        Ok(n)
    }

    fn consume(&mut self, end: usize) {
        self.buf.copy_within(end..self.len, 0);
        self.len -= end;
    }
}

/// How much of `raw` to accept after a read of `n` bytes. Only a scalar cut off by the read waits
/// for more; malformed bytes are released at once so that validation reports them.
pub fn chunk_end(raw: &[u8], n: usize) -> usize {
    let tail = &raw[raw.len().saturating_sub(3)..];
    match tail.iter().rposition(|b| *b >= 0xc0) {
        Some(k) if n > 0 => match std::str::from_utf8(&tail[k..]) {
            Err(e) if e.error_len().is_none() => raw.len() - (tail.len() - k),
            _ => raw.len(),
        },
        _ => raw.len(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Until {
    Eof,
    Deferred,
}

enum Source<'a, F> {
    Stdin,
    Next(&'a F),
    At(&'a F, u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Validate,
    /// The bytes come back from the private scratch file, where only valid ones were written.
    Trusted,
}

pub struct Job<'a, F, S> {
    pub fs: &'a F,
    pub io: &'a mut S,
    pub renderer: Renderer,
    pub raw: Raw,
    pub out: Vec<u8>,
}

impl<F: Fs, S: Stdio> Job<'_, F, S> {
    fn flush(&mut self) -> Result<(), Failure> {
        if !self.out.is_empty() {
            write_stdout(self.io, &self.out)?;
            self.out.clear();
        }
        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), Failure> {
        self.renderer.finish(&mut self.out);
        self.flush()
    }

    fn validate(&self, end: usize) -> Result<(), Failure> {
        if is_utf8(&self.raw.view()[..end]) {
            Ok(())
        } else {
            Err(Failure::Malformed)
        }
    }

    fn feed_chunk(&mut self, end: usize) -> Result<(), Failure> {
        if end > 0 {
            self.renderer.feed(&self.raw.view()[..end], &mut self.out);
            self.raw.consume(end);
        }
        self.flush()
    }

    pub fn accept_chunk(&mut self, end: usize) -> Result<(), Failure> {
        self.validate(end)?;
        self.feed_chunk(end)
    }

    /// Feeds chunks from `src` until its end or, with `Until::Deferred`, until enough output
    /// waits for definitions. Accepted chunks are also copied to `spool`. Returns the number of
    /// accepted bytes, which is less than was read while a split scalar is held.
    fn stream(
        &mut self,
        src: Source<'_, F::Fd>,
        path: &OsStr,
        until: Until,
        mode: Mode,
        spool: Option<&Spool<F::Fd>>,
    ) -> Result<(Until, u64), Failure> {
        let (mut taken, mut accepted) = (0, 0);
        loop {
            let n = loop {
                let done = self.raw.fill(|buf| match src {
                    Source::Stdin => self.io.read_in(buf),
                    Source::Next(fd) => self.fs.read(fd, buf),
                    Source::At(fd, start) => self.fs.read_at(fd, start + taken, buf),
                });
                match done {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    done => break done.map_err(at_path(path))?,
                }
            };
            taken += n as u64;
            let end = chunk_end(self.raw.view(), n);
            if let Some(spool) = spool {
                self.validate(end)?;
                let chunk = &self.raw.view()[..end];
                let done = self.fs.write_all(&spool.fd, chunk);
                done.map_err(at_path(&spool.path))?;
                self.feed_chunk(end)?;
            } else if mode == Mode::Validate {
                self.accept_chunk(end)?;
            } else {
                self.feed_chunk(end)?;
            }
            accepted += end as u64;
            if n == 0 {
                return Ok((Until::Eof, accepted));
            }
            if until == Until::Deferred && self.renderer.deferred_bytes() >= READ_CHUNK {
                return Ok((Until::Deferred, accepted));
            }
        }
    }

    /// A definition at the end may resolve a link at the start of a pipe. Once enough output
    /// waits, the rest is indexed while it is copied to a scratch file, then replayed from there.
    fn stdin(&mut self) -> Result<(), Failure> {
        let name = OsStr::new("<stdin>");
        let (stop, _) = self.stream(Source::Stdin, name, Until::Deferred, Mode::Validate, None)?;
        if stop == Until::Eof {
            return Ok(());
        }
        let spool = Spool::open(self.fs)?;
        let point = self.renderer.begin_index();
        let (_, indexed) = self.stream(
            Source::Stdin,
            name,
            Until::Eof,
            Mode::Validate,
            Some(&spool),
        )?;
        self.renderer.rewind(point);
        let from = Source::At(&spool.fd, 0);
        let (_, replayed) = self.stream(from, &spool.path, Until::Eof, Mode::Trusted, None)?;
        whole(indexed, replayed, &spool.path)
    }

    fn file(&mut self, path: &OsStr) -> Result<(), Failure> {
        let fd = self.fs.open(Path::new(path)).map_err(at_path(path))?;
        let stat = self.fs.stat(&fd).map_err(at_path(path))?;
        if stat.kind == Kind::Dir {
            return Err(at_path(path)(io::Error::from_raw_os_error(libc::EISDIR)));
        }
        // Small files and pipes named on the command line simply wait for their end.
        let until = if stat.kind == Kind::File && stat.len > READ_CHUNK as u64 {
            Until::Deferred
        } else {
            Until::Eof
        };
        let (stop, start) = self.stream(Source::Next(&fd), path, until, Mode::Validate, None)?;
        if stop == Until::Eof {
            return Ok(());
        }
        // The replay starts where the accepted bytes end, so it reads a held scalar again.
        let point = self.renderer.begin_index();
        let from = Source::Next(&fd);
        let (_, indexed) = self.stream(from, path, Until::Eof, Mode::Validate, None)?;
        self.renderer.rewind(point);
        let from = Source::At(&fd, start);
        let (_, replayed) = self.stream(from, path, Until::Eof, Mode::Validate, None)?;
        whole(indexed, replayed, path)
    }
}

fn whole(indexed: u64, replayed: u64, path: &OsStr) -> Result<(), Failure> {
    if replayed < indexed {
        return Err(at_path(path)(io::ErrorKind::UnexpectedEof.into()));
    }
    Ok(())
}

const SPOOL_ATTEMPTS: u64 = 64;

/// A private scratch file. It is unlinked as soon as it is open, so nothing is left behind even
/// if the process is killed.
struct Spool<Fd> {
    path: OsString,
    fd: Fd,
}

impl<Fd> Spool<Fd> {
    fn open(fs: &impl Fs<Fd = Fd>) -> Result<Self, Failure> {
        let taken = || io::Error::from_raw_os_error(libc::EEXIST);
        let base = fs.temp_dir();
        let (pid, seed) = fs.temp_seed();
        for attempt in 0..SPOOL_ATTEMPTS {
            let dir = base.join(format!("hmd-{pid}-{:x}", seed.wrapping_add(attempt)));
            match fs.create_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                done => done.map_err(at_path(&dir))?,
            }
            let path = dir.join("spool");
            // Best effort: a leftover empty directory is not worth failing for.
            let remove_dir = || drop(fs.remove_dir(&dir));
            let fd = fs.create_new(&path).map_err(|e| {
                remove_dir();
                at_path(&path)(e)
            })?;
            let stat = fs.stat(&fd);
            if let Ok(stat) = &stat
                && (stat.kind != Kind::File || stat.len != 0)
            {
                // Something else got hold of the name; leave it alone.
                return Err(at_path(&path)(taken()));
            }
            let _ = fs.remove_file(&path);
            remove_dir();
            stat.map_err(at_path(&path))?;
            return Ok(Spool {
                path: path.into(),
                fd,
            });
        }
        Err(at_path(&base)(taken()))
    }
}

fn run(action: Action, fs: &impl Fs, io: &mut impl Stdio) -> Result<(), Failure> {
    let args = match action {
        Action::Print(text) => return write_stdout(io, text.as_bytes()),
        Action::Render(args) => args,
    };
    let mut job = Job {
        fs,
        io,
        renderer: renderer(&args),
        raw: Raw::new(),
        out: Vec::with_capacity(READ_CHUNK * 2),
    };
    match &args.file {
        Some(path) => job.file(path)?,
        None => job.stdin()?,
    }
    job.finish()
}

/// Runs the words after the program name and returns the exit code.
pub fn exec(words: Vec<OsString>, fs: &impl Fs, io: &mut impl Stdio) -> u8 {
    let action = match cli::parse(words) {
        Ok(action) => action,
        Err(text) => {
            io.eprintln(&text);
            return 2;
        }
    };
    match run(action, fs, io) {
        Ok(()) | Err(Failure::ClosedOutput) => return 0,
        Err(Failure::Malformed) => io.eprintln("hmd: the input is not UTF-8"),
        Err(Failure::Io { path, error }) => {
            let path = if path.is_empty() { "''" } else { &path };
            io.eprintln(&format!("hmd: {path}: {}", message(&error)));
        }
    }
    2
}
