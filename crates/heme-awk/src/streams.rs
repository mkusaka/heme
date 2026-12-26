//! Output buffering, redirections, pipes and child processes.

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus, Stdio};

use hashbrown::HashMap;

use crate::ast::Redir;
use crate::input::{Reader, Source};
use crate::sys;
use crate::utf::display;
use crate::vm::Fail;

#[cfg(test)]
#[path = "tests/streams.rs"]
mod ported;

pub const BUF: usize = 256 * 1024;
/// Regular output files kept open at once. More are closed and reopened for append.
const MAX_OPEN: usize = 128;

struct OutFile {
    path: Vec<u8>,
    file: Option<File>,
    regular: bool,
    buf: Vec<u8>,
}

struct OutPipe {
    cmd: Vec<u8>,
    child: Child,
    buf: Vec<u8>,
    /// The reader is gone; further output is discarded.
    broken: bool,
}

pub struct InStream {
    key: Vec<u8>,
    pipe: bool,
    pub reader: Reader,
}

#[derive(PartialEq)]
enum Flushed {
    Ok,
    Broken,
    Failed,
}

pub struct Streams {
    pub out: Vec<u8>,
    /// Standard output was closed by its reader.
    pub epipe: bool,
    /// Some write failed; the exit status must not be 0.
    pub failed: bool,
    posix: bool,
    /// `SIGPIPE` is ignored because this process asked for it, not its parent.
    ignoring_sigpipe: bool,
    files: Vec<Option<OutFile>>,
    file_ids: HashMap<Vec<u8>, usize>,
    pipes: Vec<OutPipe>,
    pub inputs: Vec<InStream>,
}

fn write_fd(fd: i32, mut b: &[u8]) -> io::Result<()> {
    while !b.is_empty() {
        match sys::write(fd, b) {
            Ok(n) => b = &b[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub fn write_stderr(b: &[u8]) {
    // There is nowhere to report a failure to write a diagnostic.
    let _ = write_fd(2, b);
}

fn status(s: io::Result<ExitStatus>) -> i32 {
    match s {
        Ok(s) => s
            .code()
            .or_else(|| s.signal().map(|n| 256 + n))
            .unwrap_or(-1),
        Err(_) => -1,
    }
}

fn sigpipe_ignored() -> bool {
    // SAFETY: `sigaction` with a null new action only fills `old`, for which zeroed
    // memory is a valid initial value.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGPIPE, std::ptr::null(), &mut old);
        old.sa_sigaction == libc::SIG_IGN
    }
}

impl Streams {
    pub fn new(posix: bool) -> Streams {
        Streams {
            out: Vec::with_capacity(4096),
            epipe: false,
            failed: false,
            posix,
            ignoring_sigpipe: false,
            files: vec![],
            file_ids: HashMap::new(),
            pipes: vec![],
            inputs: vec![],
        }
    }

    fn shell(&self, cmd: &[u8]) -> Command {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(OsStr::from_bytes(cmd));
        // The standard library gives children the default SIGPIPE action. One that this
        // process inherited as ignored stays ignored in them, as with a plain exec.
        if !self.ignoring_sigpipe && sigpipe_ignored() {
            // SAFETY: `signal` is async-signal-safe and touches no memory.
            unsafe {
                c.pre_exec(|| {
                    libc::signal(libc::SIGPIPE, libc::SIG_IGN);
                    Ok(())
                })
            };
        }
        c
    }

    /// Called after each write to `out`.
    pub fn check_out(&mut self) -> Result<(), Fail> {
        if self.out.len() >= BUF {
            return self.flush_out();
        }
        Ok(())
    }

    pub fn flush_out(&mut self) -> Result<(), Fail> {
        if self.out.is_empty() {
            return Ok(());
        }
        let r = self.write_out(&self.out);
        self.out.clear();
        self.written(r)
    }

    /// Appends to `out`, except that a long text is written at once and not copied.
    pub fn put(&mut self, text: &[u8]) -> Result<(), Fail> {
        if text.len() < BUF {
            self.out.extend_from_slice(text);
            return Ok(());
        }
        self.flush_out()?;
        let r = self.write_out(text);
        self.written(r)
    }

    fn write_out(&self, text: &[u8]) -> io::Result<()> {
        if self.epipe {
            return Ok(());
        }
        write_fd(1, text)
    }

    fn written(&mut self, r: io::Result<()>) -> Result<(), Fail> {
        match r {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                self.epipe = true;
                Ok(())
            }
            Err(_) => {
                self.failed = true;
                Err(Fail::new("error writing standard output"))
            }
            Ok(()) => Ok(()),
        }
    }

    fn open_count(&self) -> usize {
        self.files
            .iter()
            .flatten()
            .filter(|f| f.regular && f.file.is_some())
            .count()
    }

    fn open(path: &[u8], append: bool) -> io::Result<(File, bool)> {
        let mut o = OpenOptions::new();
        o.create(true);
        if append {
            o.append(true);
        } else {
            o.write(true).truncate(true);
        }
        let f = sys::open_with(&o, path)?;
        let regular = f.metadata().is_ok_and(|m| m.is_file());
        Ok((f, regular))
    }

    /// Closes the oldest regular file when too many are open. Returns the index of a file
    /// whose flush failed.
    fn make_room(&mut self, except: usize) -> Option<usize> {
        if self.open_count() < MAX_OPEN {
            return None;
        }
        let i = (0..self.files.len()).find(|i| {
            *i != except
                && self.files[*i]
                    .as_ref()
                    .is_some_and(|f| f.regular && f.file.is_some())
        })?;
        let failed = self.flush_file(i);
        if let Some(f) = &mut self.files[i] {
            f.file = None;
        }
        failed
    }

    /// Returns the index of the file that could not be written, which can be one closed to
    /// make room.
    fn flush_file(&mut self, i: usize) -> Option<usize> {
        let f = self.files[i].as_ref()?;
        if f.buf.is_empty() {
            return None;
        }
        let mut bad = None;
        if f.file.is_none() {
            bad = self.make_room(i);
        }
        let f = self.files[i].as_mut()?;
        if f.file.is_none() {
            f.file = Streams::open(&f.path, true).ok().map(|o| o.0);
        }
        let ok = f
            .file
            .as_mut()
            .is_some_and(|w| sys::write_file(w, &f.buf).is_ok());
        f.buf.clear();
        if !ok {
            self.failed = true;
            bad = bad.or(Some(i));
        }
        bad
    }

    fn file_error(&self, i: usize) -> Fail {
        let path = self.files[i].as_ref().map_or(&[][..], |f| &f.path);
        Fail::new(format!("error writing file {}", display(path)))
    }

    fn flush_pipe(&mut self, i: usize) -> Flushed {
        let p = &mut self.pipes[i];
        if p.broken {
            p.buf.clear();
            return Flushed::Broken;
        }
        let r = match &mut p.child.stdin {
            Some(w) => w.write_all(&p.buf),
            None => Ok(()),
        };
        p.buf.clear();
        match r {
            Ok(()) => Flushed::Ok,
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                p.broken = true;
                Flushed::Broken
            }
            Err(_) => {
                self.failed = true;
                Flushed::Failed
            }
        }
    }

    fn pipe_error(&self, i: usize) -> Fail {
        Fail::new(format!(
            "error writing pipe {}",
            display(&self.pipes[i].cmd)
        ))
    }

    pub fn flush_all(&mut self) -> Result<(), Fail> {
        self.flush_out()?;
        for i in 0..self.files.len() {
            if let Some(bad) = self.flush_file(i) {
                return Err(self.file_error(bad));
            }
        }
        for i in 0..self.pipes.len() {
            if self.flush_pipe(i) == Flushed::Failed {
                return Err(self.pipe_error(i));
            }
        }
        Ok(())
    }

    /// `fflush`: everything for an empty name. Returns 0 or -1.
    pub fn fflush(&mut self, name: &[u8]) -> i32 {
        let mut ok = true;
        if name.is_empty() || (!self.posix && name == b"/dev/stdout") {
            ok = self.flush_out().is_ok() && !self.epipe;
            if name.is_empty() {
                for i in 0..self.files.len() {
                    ok &= self.flush_file(i).is_none();
                }
                for i in 0..self.pipes.len() {
                    ok &= self.flush_pipe(i) == Flushed::Ok;
                }
            }
        } else if self.posix || name != b"/dev/stderr" {
            ok = if let Some(i) = self.file_ids.get(name).copied() {
                self.flush_file(i).is_none()
            } else if let Some(i) = self.pipes.iter().position(|p| p.cmd == name) {
                self.flush_pipe(i) == Flushed::Ok
            } else {
                false
            };
        }
        if ok { 0 } else { -1 }
    }

    /// Writes to a redirection target, opening it on first use.
    pub fn write(&mut self, how: Redir, target: &[u8], bytes: &[u8]) -> Result<(), Fail> {
        if target.is_empty() {
            return Err(Fail::new("null file name in print or getline"));
        }
        if how == Redir::Pipe {
            return self.write_pipe(target, bytes);
        }
        if !self.posix {
            if target == b"/dev/stdout" {
                self.out.extend_from_slice(bytes);
                return self.check_out();
            }
            if target == b"/dev/stderr" {
                write_stderr(bytes);
                return Ok(());
            }
        }
        let i = match self.file_ids.get(target) {
            Some(i) => *i,
            None => {
                if let Some(bad) = self.make_room(usize::MAX) {
                    return Err(self.file_error(bad));
                }
                let (file, regular) = Streams::open(target, how == Redir::Append)
                    .map_err(|_| Fail::new(format!("can't open file {}", display(target))))?;
                let entry = Some(OutFile {
                    path: target.to_vec(),
                    file: Some(file),
                    regular,
                    buf: vec![],
                });
                let i = match self.files.iter().position(Option::is_none) {
                    Some(i) => {
                        self.files[i] = entry;
                        i
                    }
                    None => {
                        self.files.push(entry);
                        self.files.len() - 1
                    }
                };
                self.file_ids.insert(target.to_vec(), i);
                i
            }
        };
        let f = self.files[i].as_mut().expect("open output file");
        f.buf.extend_from_slice(bytes);
        if f.buf.len() >= BUF
            && let Some(bad) = self.flush_file(i)
        {
            return Err(self.file_error(bad));
        }
        Ok(())
    }

    fn write_pipe(&mut self, cmd: &[u8], bytes: &[u8]) -> Result<(), Fail> {
        let i = match self.pipes.iter().position(|p| p.cmd == cmd) {
            Some(i) => i,
            None => {
                // The child shares standard output, so earlier text must go first.
                self.flush_out()?;
                if self.epipe {
                    return Ok(());
                }
                if !self.ignoring_sigpipe && !sigpipe_ignored() {
                    // A filter that exits early must not kill the interpreter.
                    // SAFETY: changes one signal disposition; no handler is installed.
                    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
                    self.ignoring_sigpipe = true;
                }
                let child = sys::spawn(self.shell(cmd).stdin(Stdio::piped()))
                    .map_err(|_| Fail::new(format!("can't open pipe {}", display(cmd))))?;
                self.pipes.push(OutPipe {
                    cmd: cmd.to_vec(),
                    child,
                    buf: vec![],
                    broken: false,
                });
                self.pipes.len() - 1
            }
        };
        let p = &mut self.pipes[i];
        if !p.broken {
            p.buf.extend_from_slice(bytes);
        }
        if p.buf.len() >= BUF && self.flush_pipe(i) == Flushed::Failed {
            return Err(self.pipe_error(i));
        }
        Ok(())
    }

    /// The stream for `getline < file` or `cmd | getline`, or `None` if it cannot be opened.
    pub fn input(&mut self, name: &[u8], pipe: bool) -> Result<Option<usize>, Fail> {
        if name.is_empty() {
            return Err(Fail::new("null file name in print or getline"));
        }
        if let Some(i) = self
            .inputs
            .iter()
            .position(|s| s.pipe == pipe && s.key == name)
        {
            return Ok(Some(i));
        }
        let src = if pipe {
            self.flush_all()?;
            let child = sys::spawn(self.shell(name).stdout(Stdio::piped()));
            let Ok(mut child) = child else {
                return Ok(None);
            };
            let out = child.stdout.take().expect("piped stdout");
            Source::Pipe(child, out)
        } else {
            // Text printed to the file so far must be visible.
            if let Some(i) = self.file_ids.get(name).copied()
                && let Some(bad) = self.flush_file(i)
            {
                return Err(self.file_error(bad));
            }
            if name == b"-" || (!self.posix && name == b"/dev/stdin") {
                Source::Stdin
            } else {
                match sys::open(name) {
                    Ok(f) => Source::File(f),
                    Err(_) => return Ok(None),
                }
            }
        };
        self.inputs.push(InStream {
            key: name.to_vec(),
            pipe,
            reader: Reader::new(src),
        });
        Ok(Some(self.inputs.len() - 1))
    }

    fn finish_pipe(mut p: OutPipe) -> i32 {
        drop(p.child.stdin.take());
        status(p.child.wait())
    }

    /// Closes one stream: an output file, else an output pipe, else an input.
    pub fn close(&mut self, name: &[u8]) -> i32 {
        if let Some(i) = self.file_ids.remove(name) {
            let ok = self.flush_file(i).is_none();
            self.files[i] = None;
            return if ok { 0 } else { -1 };
        }
        if let Some(i) = self.pipes.iter().position(|p| p.cmd == name) {
            let flushed = self.flush_pipe(i);
            let rc = Streams::finish_pipe(self.pipes.remove(i));
            return if flushed == Flushed::Failed && rc == 0 {
                -1
            } else {
                rc
            };
        }
        let Some(i) = self.inputs.iter().position(|s| s.key == name) else {
            return -1;
        };
        close_source(self.inputs.remove(i).reader.src)
    }

    pub fn system(&mut self, cmd: &[u8]) -> Result<i32, Fail> {
        self.flush_all()?;
        if cmd.is_empty() {
            return Ok(0);
        }
        Ok(status(sys::run(&mut self.shell(cmd))))
    }

    /// Closes everything at exit and waits for the children.
    pub fn close_all(&mut self) {
        for i in 0..self.files.len() {
            self.flush_file(i);
        }
        self.files.clear();
        for i in 0..self.pipes.len() {
            self.flush_pipe(i);
        }
        for p in self.pipes.drain(..) {
            Streams::finish_pipe(p);
        }
        for s in self.inputs.drain(..) {
            close_source(s.reader.src);
        }
    }
}

/// Closes an input and returns the exit status of its command, if it is one.
fn close_source(src: Source) -> i32 {
    match src {
        Source::Pipe(mut child, out) => {
            drop(out);
            status(child.wait())
        }
        _ => 0,
    }
}
