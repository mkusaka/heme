//! `hmd`: renders Markdown as ANSI for a terminal or as HTML, streaming files and pipes.
mod ansi;
mod autolink;
mod blocks;
mod bytes;
mod cli;
mod ctl;
mod entity;
mod html;
mod inline;
mod raw;
mod reference;
mod startup;
mod stream;
mod tables;
mod unicode;
mod url;

use std::ffi::OsStr;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::path::PathBuf;
use std::process::ExitCode;
use stream::Renderer;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flavor {
    /// The tool's own style: compact HTML5, heading ids, tables, tasks and `~~` strikes.
    Document,
    CommonMark,
    Gfm,
}

/// Read size, and the amount of withheld output that triggers indexing and replay.
const CHUNK: usize = 65_536;

enum Failure {
    /// The reader of stdout went away, which is not an error.
    ClosedOutput,
    Io {
        path: String,
        error: io::Error,
    },
    Utf8,
}

fn at_path(path: &OsStr) -> impl Fn(io::Error) -> Failure + '_ {
    |error| Failure::Io {
        path: cli::display(path.as_bytes()),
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

struct Stdout {
    file: File,
    buf: Vec<u8>,
}

impl Stdout {
    fn new() -> Result<Self, Failure> {
        // A duplicate of the descriptor avoids the line buffering of `io::stdout`.
        let file = io::stdout().as_fd().try_clone_to_owned();
        Ok(Stdout {
            file: file.map_err(at_path(OsStr::new("<stdout>")))?.into(),
            buf: Vec::with_capacity(CHUNK * 2),
        })
    }

    fn flush(&mut self) -> Result<(), Failure> {
        if self.buf.is_empty() {
            return Ok(());
        }
        // A closed descriptor only matters once there is something to write.
        let done = startup::check(1).and_then(|()| self.file.write_all(&self.buf));
        self.buf.clear();
        done.map_err(|e| match e.kind() {
            io::ErrorKind::BrokenPipe => Failure::ClosedOutput,
            _ => at_path(OsStr::new("<stdout>"))(e),
        })
    }
}

#[derive(PartialEq, Eq)]
enum Stop {
    Eof,
    Deferred,
}

/// Bytes read but not yet accepted: at most the start of one split scalar between reads.
struct Reader {
    buf: Vec<u8>,
    held: usize,
}

struct Job {
    renderer: Renderer,
    out: Stdout,
    reader: Reader,
}

impl Job {
    /// Feeds chunks from `read`, which gets the number of bytes read so far, until the end of the
    /// input or, with `until_deferred`, until enough output waits for definitions. Accepted
    /// chunks are also copied to `spool`. Returns the number of accepted bytes.
    fn pump(
        &mut self,
        mut read: impl FnMut(&mut [u8], u64) -> io::Result<usize>,
        path: &OsStr,
        until_deferred: bool,
        spool: Option<&File>,
    ) -> Result<(Stop, u64), Failure> {
        let (mut taken, mut accepted) = (0u64, 0u64);
        loop {
            let Reader { buf, held } = &mut self.reader;
            let n = loop {
                match read(&mut buf[*held..], taken) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    done => break done.map_err(at_path(path))?,
                }
            };
            taken += n as u64;
            let len = *held + n;
            // Only a scalar cut off by the read may wait for more bytes.
            let end = match std::str::from_utf8(&buf[..len]) {
                Ok(_) => len,
                Err(e) if e.error_len().is_none() && n > 0 => e.valid_up_to(),
                Err(_) => return Err(Failure::Utf8),
            };
            if let Some(mut file) = spool {
                file.write_all(&buf[..end])
                    .map_err(at_path(OsStr::new("<spool>")))?;
            }
            self.renderer.feed(&buf[..end], &mut self.out.buf);
            buf.copy_within(end..len, 0);
            *held = len - end;
            accepted += end as u64;
            self.out.flush()?;
            if n == 0 {
                return Ok((Stop::Eof, accepted));
            }
            if until_deferred && self.renderer.deferred_bytes() >= CHUNK {
                return Ok((Stop::Deferred, accepted));
            }
        }
    }

    fn replay(
        &mut self,
        file: &File,
        from: u64,
        indexed: u64,
        path: &OsStr,
    ) -> Result<(), Failure> {
        let read = |buf: &mut [u8], at: u64| file.read_at(buf, from + at);
        let (_, replayed) = self.pump(read, path, false, None)?;
        if replayed < indexed {
            let error = io::ErrorKind::UnexpectedEof.into();
            return Err(at_path(path)(error));
        }
        Ok(())
    }

    fn file(&mut self, path: &OsStr) -> Result<(), Failure> {
        startup::check_path(path.as_bytes()).map_err(at_path(path))?;
        let mut file = File::open(path).map_err(at_path(path))?;
        let meta = file.metadata().map_err(at_path(path))?;
        if meta.is_dir() {
            return Err(at_path(path)(io::Error::from_raw_os_error(libc::EISDIR)));
        }
        // Small files and pipes named on the command line simply wait for their end.
        let large = meta.is_file() && meta.len() > CHUNK as u64;
        let (stop, start) = self.pump(|b, _| file.read(b), path, large, None)?;
        if stop == Stop::Deferred {
            // The replay starts where the accepted bytes end, so it reads a held scalar again.
            let point = self.renderer.begin_index();
            let (_, indexed) = self.pump(|b, _| file.read(b), path, false, None)?;
            self.renderer.rewind(point);
            self.replay(&file, start, indexed, path)?;
        }
        Ok(())
    }

    fn stdin(&mut self) -> Result<(), Failure> {
        let name = OsStr::new("<stdin>");
        let owned = startup::check(0).and_then(|()| io::stdin().as_fd().try_clone_to_owned());
        let mut file: File = owned.map_err(at_path(name))?.into();
        let (stop, _) = self.pump(|b, _| file.read(b), name, true, None)?;
        if stop == Stop::Deferred {
            let spool = spool_file()?;
            let point = self.renderer.begin_index();
            let (_, indexed) = self.pump(|b, _| file.read(b), name, false, Some(&spool))?;
            self.renderer.rewind(point);
            self.replay(&spool, 0, indexed, OsStr::new("<spool>"))?;
        }
        Ok(())
    }
}

/// A private read-write scratch file without a name: it is unlinked as soon as it is open, so
/// nothing is left behind even if the process is killed.
fn spool_file() -> Result<File, Failure> {
    let base = std::env::var_os("TMPDIR").filter(|d| !d.is_empty());
    let base = PathBuf::from(base.unwrap_or_else(|| "/tmp".into()));
    let seed = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_nanos() as u64);
    for attempt in 0..64 {
        let name = format!(
            "hmd-{}-{:x}",
            std::process::id(),
            seed.wrapping_add(attempt)
        );
        let dir = base.join(name);
        match DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            done => done.map_err(at_path(dir.as_os_str()))?,
        }
        let path = dir.join("spool");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path);
        // Best effort: a leftover empty directory is not worth failing for.
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
        return file.map_err(at_path(path.as_os_str()));
    }
    Err(at_path(base.as_os_str())(
        io::ErrorKind::AlreadyExists.into(),
    ))
}

fn run(action: cli::Action) -> Result<(), Failure> {
    let mut out = Stdout::new()?;
    let args = match action {
        cli::Action::Print(text) => {
            out.buf.extend_from_slice(text.as_bytes());
            return out.flush();
        }
        cli::Action::Render(args) => args,
    };
    let renderer = if args.html {
        Renderer::html(html::Options {
            flavor: args.flavor,
            unsafe_html: args.unsafe_html,
        })
    } else {
        Renderer::ansi(args.width, args.flavor)
    };
    let mut job = Job {
        renderer,
        out,
        reader: Reader {
            buf: vec![0; CHUNK],
            held: 0,
        },
    };
    match &args.file {
        Some(path) => job.file(path)?,
        None => job.stdin()?,
    }
    job.renderer.finish(&mut job.out.buf);
    job.out.flush()
}

fn main() -> ExitCode {
    let action = match cli::parse(std::env::args_os().skip(1).collect()) {
        Ok(action) => action,
        Err(text) => {
            eprintln!("{text}");
            return ExitCode::from(2);
        }
    };
    match run(action) {
        Ok(()) | Err(Failure::ClosedOutput) => return ExitCode::SUCCESS,
        Err(Failure::Utf8) => eprintln!("hmd: the input is not UTF-8"),
        Err(Failure::Io { path, error }) => {
            let path = if path.is_empty() { "''" } else { &path };
            eprintln!("hmd: {path}: {}", message(&error));
        }
    }
    ExitCode::from(2)
}
