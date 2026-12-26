//! Where output goes: standard output, or a pager that starts with the first byte.
use crate::types::is_ascii_space;
use std::fs::File;
use std::io::{self, ErrorKind, Write};
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const DEFAULT_PAGER: &str = "less --RAW-CONTROL-CHARS --quit-if-one-screen --no-init";
/// `write(2)` rejects sizes above `INT_MAX` on macOS.
const MAX_WRITE: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SinkErr {
    /// The reader went away, which ends the run quietly.
    BrokenPipe,
    Io,
}

impl From<io::Error> for SinkErr {
    fn from(e: io::Error) -> Self {
        if e.kind() == ErrorKind::BrokenPipe {
            SinkErr::BrokenPipe
        } else {
            SinkErr::Io
        }
    }
}

enum Pager {
    Off,
    /// Start on the first write, so an empty or idle input never opens one.
    Wanted(Option<String>),
    Running(Child),
}

pub struct Sink {
    stdout: Option<File>,
    pager: Pager,
    failed: bool,
}

impl Sink {
    /// `stdout_closed` is the state before the Rust runtime reopened the descriptor.
    pub fn stdout(stdout_closed: bool) -> Self {
        let dup = || io::stdout().as_fd().try_clone_to_owned().ok();
        Sink {
            stdout: if stdout_closed { None } else { dup() }.map(File::from),
            pager: Pager::Off,
            failed: false,
        }
    }

    pub fn want_pager(&mut self, command: Option<String>) {
        self.pager = Pager::Wanted(command);
    }

    pub fn pager_wanted(&self) -> bool {
        matches!(self.pager, Pager::Wanted(_))
    }

    pub fn pager_running(&self) -> bool {
        matches!(self.pager, Pager::Running(_))
    }

    pub fn pager_exited(&mut self) -> bool {
        match &mut self.pager {
            Pager::Running(child) => !matches!(child.try_wait(), Ok(None)),
            _ => false,
        }
    }

    /// Stop paging before reading a terminal: a pager would compete for its keys.
    pub fn disable_pager(&mut self) {
        self.failed |= !self.finish_pager();
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), SinkErr> {
        if bytes.is_empty() {
            return Ok(());
        }
        if let Pager::Wanted(command) = &mut self.pager {
            let command = command.take();
            self.pager = spawn_pager(command.as_deref()).map_or(Pager::Off, Pager::Running);
        }
        if let Pager::Running(child) = &mut self.pager {
            let pipe = child.stdin.as_mut().ok_or(SinkErr::Io)?;
            return pipe.write_all(bytes).map_err(|e| {
                let e = SinkErr::from(e);
                if e == SinkErr::Io {
                    self.failed = true;
                    let _ = child.kill();
                }
                e
            });
        }
        let out = self.stdout.as_mut().ok_or(SinkErr::Io)?;
        for chunk in bytes.chunks(MAX_WRITE) {
            out.write_all(chunk)?;
        }
        Ok(())
    }

    /// Close the pager's input and wait for it. Returns whether it ended well: with code 0, or
    /// by SIGPIPE because its own reader went away.
    fn finish_pager(&mut self) -> bool {
        let Pager::Running(mut child) = std::mem::replace(&mut self.pager, Pager::Off) else {
            return true;
        };
        // `wait` drops the child's stdin first.
        let ok = child
            .wait()
            .is_ok_and(|s| s.success() || s.signal() == Some(libc::SIGPIPE));
        restore_sigint();
        ok
    }

    pub fn close(mut self) -> bool {
        self.finish_pager() && !self.failed
    }
}

/// `--pager ""` or `BAT_PAGER=""`: page with nothing.
pub fn pager_is_blank(command: Option<&str>) -> bool {
    command.is_some_and(|c| c.chars().all(is_ascii_space))
}

/// A pager that cannot be found or started falls back to standard output.
fn spawn_pager(command: Option<&str>) -> Option<Child> {
    let mut words = command
        .unwrap_or(DEFAULT_PAGER)
        .split(is_ascii_space)
        .filter(|w| !w.is_empty());
    let program = which(words.next()?)?;
    // Handlers reset to the default in the child, so only the pager reacts to Ctrl-C.
    hold_sigint();
    let child = Command::new(program)
        .args(words)
        .stdin(Stdio::piped())
        .spawn()
        .ok();
    if child.is_none() {
        restore_sigint();
    }
    child
}

fn which(program: &str) -> Option<PathBuf> {
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|p| executable(p));
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(program))
        .find(|p| executable(p))
}

extern "C" fn on_sigint(_: libc::c_int) {}

fn hold_sigint() {
    set_sigint(on_sigint as *const () as libc::sighandler_t);
}

fn restore_sigint() {
    set_sigint(libc::SIG_DFL);
}

/// Replace the disposition of SIGINT unless the caller of this process ignores it.
fn set_sigint(handler: libc::sighandler_t) {
    // SAFETY: `on_sigint` does nothing, so it is async-signal-safe, and both `sigaction` structs
    // are fully initialized locals.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGINT, std::ptr::null(), &mut old);
        if old.sa_sigaction == libc::SIG_IGN {
            return;
        }
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = handler;
        new.sa_flags = libc::SA_RESTART;
        libc::sigaction(libc::SIGINT, &new, std::ptr::null_mut());
    }
}

/// An inherited `SIG_IGN` would make the kernel reap the pager and lose its exit status.
pub fn reset_ignored_sigchld() {
    // SAFETY: only the disposition of SIGCHLD is read and, if ignored, set to the default,
    // before any thread or child exists.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        libc::sigaction(libc::SIGCHLD, std::ptr::null(), &mut old);
        if old.sa_sigaction == libc::SIG_IGN || old.sa_flags & libc::SA_NOCLDWAIT != 0 {
            libc::signal(libc::SIGCHLD, libc::SIG_DFL);
        }
    }
}
