//! Input lines, output streams, `w` files and in-place targets.
use crate::err::{Res, SedError, os_message};
use crate::sys::{self, Source};
use memchr::memchr;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const BUF: usize = 256 * 1024;

fn write_error(_: io::Error) -> SedError {
    SedError::fatal("write error")
}

// ---- Output ----

/// The main output: standard output or the temporary of an `-i` edit.
pub struct Output {
    file: Option<File>,
    pub buf: Vec<u8>,
    /// The reader of standard output went away. The run stops quietly with status 0.
    pub closed: bool,
}

impl Output {
    pub fn stdout() -> Self {
        Self {
            file: None,
            buf: Vec::with_capacity(BUF + BUF / 4),
            closed: false,
        }
    }

    pub fn to_file(file: File) -> Self {
        Self {
            file: Some(file),
            ..Self::stdout()
        }
    }

    pub fn is_stdout(&self) -> bool {
        self.file.is_none()
    }

    pub fn flush(&mut self) -> Res<()> {
        let r = if self.closed || self.buf.is_empty() {
            Ok(())
        } else if let Some(f) = &mut self.file {
            sys::write_temp(f, &self.buf)
        } else {
            sys::write_stdout(&self.buf)
        };
        self.buf.clear();
        self.settle(r)
    }

    fn settle(&mut self, r: io::Result<()>) -> Res<()> {
        match r {
            Err(e) if self.file.is_none() && e.kind() == io::ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(())
            }
            r => r.map_err(write_error),
        }
    }

    /// Writes `data` after everything buffered so far. Large pieces are not copied first.
    pub fn write(&mut self, data: &[u8]) -> Res<()> {
        if data.len() < BUF / 4 {
            self.buf.extend_from_slice(data);
            return self.flush_if_full();
        }
        self.flush()?;
        if self.closed {
            return Ok(());
        }
        let r = match &mut self.file {
            Some(f) => sys::write_temp(f, data),
            None => sys::write_stdout(data),
        };
        self.settle(r)
    }

    pub fn flush_if_full(&mut self) -> Res<()> {
        if self.buf.len() >= BUF {
            self.flush()?;
        }
        Ok(())
    }
}

enum Sink {
    Stdout,
    Stderr,
    File(File),
}

struct WriteFile {
    sink: Sink,
    buf: Vec<u8>,
    /// The last record had no separator, so the next one owes it.
    pending: bool,
}

/// Every `w` target, opened and truncated before any input is read.
pub struct WriteFiles {
    files: Vec<WriteFile>,
    unbuffered: bool,
    stdout_closed: bool,
}

impl WriteFiles {
    pub fn open(paths: &[String], unbuffered: bool) -> Res<Self> {
        let mut files = vec![];
        for p in paths {
            let sink = match p.as_str() {
                "/dev/stdout" => Sink::Stdout,
                "/dev/stderr" => Sink::Stderr,
                _ => Sink::File(File::create(sys::path(p)).map_err(|e| {
                    SedError::fatal(format!("couldn't open file {p}: {}", os_message(&e)))
                })?),
            };
            files.push(WriteFile {
                sink,
                buf: vec![],
                pending: false,
            });
        }
        Ok(Self {
            files,
            unbuffered,
            stdout_closed: false,
        })
    }

    /// One open file.
    #[cfg(test)]
    pub fn of(file: File) -> Self {
        let file = WriteFile {
            sink: Sink::File(file),
            buf: vec![],
            pending: false,
        };
        Self {
            files: vec![file],
            unbuffered: false,
            stdout_closed: false,
        }
    }

    #[cfg(test)]
    pub fn pending(&mut self, i: usize) -> &mut bool {
        &mut self.files[i].pending
    }

    pub fn is_stdout(&self, i: usize) -> bool {
        matches!(self.files[i].sink, Sink::Stdout)
    }

    pub fn write(&mut self, i: usize, data: &[u8], sep: u8, terminated: bool) -> Res<()> {
        let f = &mut self.files[i];
        if f.pending {
            f.buf.push(sep);
        }
        f.buf.extend_from_slice(data);
        if terminated {
            f.buf.push(sep);
        }
        f.pending = !terminated;
        if self.unbuffered || f.buf.len() >= BUF || !matches!(f.sink, Sink::File(_)) {
            self.flush_one(i)?;
        }
        Ok(())
    }

    fn flush_one(&mut self, i: usize) -> Res<()> {
        let f = &mut self.files[i];
        let r = match &mut f.sink {
            _ if f.buf.is_empty() => Ok(()),
            Sink::Stdout if self.stdout_closed => Ok(()),
            Sink::Stdout => match sys::write_stdout(&f.buf) {
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                    self.stdout_closed = true;
                    Ok(())
                }
                r => r,
            },
            Sink::Stderr => sys::write_stderr(&f.buf),
            Sink::File(file) => file.write_all(&f.buf),
        };
        f.buf.clear();
        r.map_err(write_error)
    }

    /// Flushes every file even after a failure and reports the first one.
    pub fn flush(&mut self) -> Res<()> {
        let mut first = Ok(());
        for i in 0..self.files.len() {
            let r = self.flush_one(i);
            if first.is_ok() {
                first = r;
            }
        }
        first
    }
}

// ---- Input ----

pub fn open_input(path: &str) -> io::Result<File> {
    let f = File::open(sys::path(path))?;
    if f.metadata()?.is_dir() {
        return Err(io::Error::from_raw_os_error(libc::EISDIR));
    }
    Ok(f)
}

/// Input read so far. `Vec` alone would have to clear the space for every read first.
#[derive(Default)]
struct Input {
    space: Vec<u8>,
    len: usize,
}

impl Input {
    fn text(&self) -> &[u8] {
        &self.space[..self.len]
    }

    fn drop_front(&mut self, n: usize) {
        self.space.copy_within(n..self.len, 0);
        self.len -= n;
    }

    /// Reads at least one more byte; `false` at end of input.
    fn fill(&mut self, file: &mut Source, whence: &str) -> Res<bool> {
        if self.space.len() < self.len + BUF {
            self.space.resize(self.len + BUF.max(self.len), 0);
        }
        loop {
            match file.read(&mut self.space[self.len..]) {
                Ok(n) => {
                    self.len += n;
                    return Ok(n > 0);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => {
                    let m = os_message(&e);
                    return Err(SedError::fatal(format!("read error{whence}: {m}")));
                }
            }
        }
    }
}

pub struct Record {
    pub terminated: bool,
    pub last: bool,
    pub file: usize,
}

pub struct Reader<'a> {
    files: &'a [String],
    next: usize,
    current: Option<Source>,
    buf: Input,
    pos: usize,
    /// How far `buf` has been searched for a separator.
    searched: usize,
    eof: bool,
    sep: u8,
    /// `-s` and `-i`: `$` is the last line of each file.
    separate: bool,
    /// Whether anything asks for `$`; otherwise the reader never looks past the current line.
    lookahead: bool,
    pub failed: bool,
    /// Blood's whole-buffer plans do not say which input failed.
    pub anonymous: bool,
}

impl<'a> Reader<'a> {
    pub fn new(files: &'a [String], sep: u8, separate: bool, uses_last: bool) -> Self {
        Self {
            files,
            next: 0,
            current: None,
            buf: Input::default(),
            pos: 0,
            searched: 0,
            eof: false,
            sep,
            separate,
            lookahead: uses_last || separate,
            failed: false,
            anonymous: false,
        }
    }

    pub fn name(&self, file: usize) -> &str {
        self.files.get(file).map_or("-", String::as_str)
    }

    /// Opens the next readable file, reporting the ones that are not.
    fn open_next(&mut self) -> bool {
        while self.next < self.files.len().max(1) {
            let name = self.files.get(self.next).map_or("-", String::as_str);
            self.next += 1;
            let opened = if name == "-" {
                sys::stdin()
            } else {
                open_input(name).map(Source::File)
            };
            match opened {
                Ok(f) => {
                    self.current = Some(f);
                    self.buf.len = 0;
                    (self.pos, self.searched, self.eof) = (0, 0, false);
                    return true;
                }
                Err(e) => {
                    self.failed = true;
                    sys::warn(&format!("can't read {name}: {}", os_message(&e)));
                }
            }
        }
        false
    }

    /// Makes at least one unread byte available, moving on to later files if `advance`.
    fn has_more(&mut self, advance: bool) -> Res<bool> {
        loop {
            if self.pos < self.buf.len {
                return Ok(true);
            }
            if self.current.is_some() && !self.eof {
                self.refill()?;
                continue;
            }
            self.current = None;
            if !advance || !self.open_next() {
                return Ok(false);
            }
        }
    }

    fn refill(&mut self) -> Res<()> {
        self.buf.drop_front(self.pos);
        self.searched -= self.pos;
        self.pos = 0;
        let whence = if self.anonymous {
            String::new()
        } else {
            format!(" on {}", self.name(self.next - 1))
        };
        let file = self.current.as_mut().unwrap();
        self.eof = !self.buf.fill(file, &whence)?;
        Ok(())
    }

    /// Appends the next line to `out`, preceded by a separator when `join`.
    pub fn read(&mut self, out: &mut Vec<u8>, join: bool) -> Res<Option<Record>> {
        if !self.has_more(true)? {
            return Ok(None);
        }
        let file = self.next - 1;
        if join {
            out.push(self.sep);
        }
        self.searched = self.pos;
        let terminated = loop {
            if let Some(n) = memchr(self.sep, &self.buf.text()[self.searched..]) {
                let end = self.searched + n;
                out.extend_from_slice(&self.buf.text()[self.pos..end]);
                self.pos = end + 1;
                break true;
            }
            self.searched = self.buf.len;
            if self.eof {
                out.extend_from_slice(&self.buf.text()[self.pos..]);
                self.pos = self.buf.len;
                break false;
            }
            self.refill()?;
        };
        self.searched = self.pos;
        let last = self.lookahead && !self.has_more(!self.separate)?;
        Ok(Some(Record {
            terminated,
            last,
            file,
        }))
    }

    /// Gives up on the rest of the current file.
    pub fn skip_file(&mut self) {
        self.current = None;
        self.buf.len = 0;
        (self.pos, self.searched) = (0, 0);
    }

    /// For whole-buffer plans: hands over the next run of complete lines (or the unterminated
    /// tail of a file) and says which file it came from.
    pub fn read_block(&mut self) -> Res<Option<(&mut [u8], usize)>> {
        if !self.has_more(true)? {
            return Ok(None);
        }
        let file = self.next - 1;
        self.searched = self.pos;
        let end = loop {
            if let Some(n) = memchr::memrchr(self.sep, &self.buf.text()[self.searched..]) {
                break self.searched + n + 1;
            }
            self.searched = self.buf.len;
            if self.eof {
                break self.buf.len;
            }
            self.refill()?;
        };
        let start = std::mem::replace(&mut self.pos, end);
        self.searched = end;
        Ok(Some((&mut self.buf.space[start..end], file)))
    }
}

// ---- In-place editing ----

/// A sibling temporary that replaces the original only once the whole edit succeeded.
pub struct InPlace {
    path: String,
    pub tmp: PathBuf,
    done: bool,
}

fn parent(path: &str) -> &Path {
    match Path::new(path).parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

fn backup_path(path: &str, suffix: &str) -> String {
    if suffix.contains('*') {
        suffix.replace('*', path)
    } else {
        format!("{path}{suffix}")
    }
}

impl InPlace {
    pub fn begin(path: &str) -> Res<(Self, Output)> {
        const DIRECTORY: &str = "cannot edit a directory";
        if path.is_empty() || path.ends_with('/') {
            return Err(SedError::fatal(DIRECTORY));
        }
        let (meta, mode) = sys::permissions(Path::new(path))
            .map_err(|_| SedError::usage("cannot stat input file"))?;
        if meta.is_dir() {
            return Err(SedError::fatal(DIRECTORY));
        }
        if !meta.is_file() {
            return Err(SedError::fatal("not a regular file"));
        }
        let leaf = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| SedError::fatal(DIRECTORY))?;
        File::open(sys::path(path)).map_err(|_| SedError::usage("cannot open input file"))?;
        let dir = Path::new(path).parent().unwrap_or(Path::new(""));
        let pid = std::process::id();
        for n in 0..1000 {
            let suffix = format!(".heme-tmp-{pid}-{n}");
            // Keep the whole name within NAME_MAX, without cutting a character in half.
            let max = leaf.len().min(254 - suffix.len());
            let keep = (0..=max).rfind(|n| leaf.is_char_boundary(*n)).unwrap();
            let tmp = dir.join(format!(".{}{suffix}", &leaf[..keep]));
            match sys::create_temp(&tmp) {
                Ok(f) => {
                    sys::chmod_temp(&f, mode & 0o777);
                    let me = Self {
                        path: path.into(),
                        tmp,
                        done: false,
                    };
                    return Ok((me, Output::to_file(f)));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(_) => break,
            }
        }
        Err(SedError::fatal("cannot create temporary file"))
    }

    /// Flushes, syncs and closes the temporary. It must be durable before it replaces the
    /// original.
    pub fn finish(mut out: Output) -> Res<()> {
        let mut done = out.flush();
        let Some(f) = out.file.take() else {
            return done;
        };
        if done.is_ok() {
            done = sys::sync_temp(&f).map_err(|_| SedError::fatal("sync error"));
        }
        done.and(sys::close_temp(f).map_err(|_| SedError::fatal("close error")))
    }

    pub fn commit(mut self, suffix: &str) -> Res<()> {
        let rename = |from: &Path, to: &Path| {
            sys::rename(from, to).map_err(|_| SedError::fatal("cannot rename file"))
        };
        let sync =
            |dir: &Path| sys::sync_dir(dir).map_err(|_| SedError::fatal("cannot sync directory"));
        let path = Path::new(&self.path);
        let dir = parent(&self.path);
        if suffix.is_empty() {
            rename(&self.tmp, path)?;
        } else {
            let backup = backup_path(&self.path, suffix);
            let backup_dir = parent(&backup);
            rename(path, Path::new(&backup))?;
            let step = if backup_dir == dir {
                Ok(())
            } else {
                sync(backup_dir)
            };
            if let Err(e) = step.and_then(|()| rename(&self.tmp, path)) {
                if sys::rename(Path::new(&backup), path).is_ok() {
                    let _ = sync(dir);
                    if backup_dir != dir {
                        let _ = sync(backup_dir);
                    }
                    return Err(e);
                }
                let _ = sync(backup_dir);
                return Err(SedError::fatal(format!(
                    "{} (failed to restore backup {backup})",
                    e.msg
                )));
            }
        }
        let synced = sync(dir);
        self.done = true;
        synced
    }
}

impl Drop for InPlace {
    fn drop(&mut self) {
        if !self.done {
            sys::remove(&self.tmp);
        }
    }
}
