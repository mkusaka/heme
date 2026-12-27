//! Translated from `std.sys.IoChild`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Immediately closes all open pipes of `c`, kills its process group (when `own_group` was set) or
    /// process tree, reaps it cleanly, and restores the scoped `SIGPIPE` guard. If the leader was
    /// already reaped (for example via [[std.sys.IoChild.try_wait]] or [[std.sys.IoChild.wait_within]])
    /// while `own_group` was set and at least one descendant remained in the group at reap time,
    /// `abort` still signals `-pgid` (never the positive reaped leader pid) and clears `pgid` to
    /// terminate remaining group members still holding it (subject to the standard POSIX caveat if
    /// the last descendant exits before `abort` and the OS wraps PIDs). On Windows, a child launched
    /// with `SpawnOptions.detached = true` has no Job Object created for this handle, so `abort`
    /// terminates only the direct child process (not grandchildren, unlike POSIX `kill(-pid)`).
    pub fn abort(self) {
        let IoChild {
            guard,
            mut child,
            mut stdin,
            mut poller,
            events: _,
            scratch: _,
            program: _,
            out_bytes: _,
            err_bytes: _,
            win,
            sigpipe,
        } = self;
        rt::PipeChildGuard::close(guard);
        let mut sigpipe_scope = Scoped::new(sigpipe, rt::io_restore_sigpipe);
        let sigpipe = &mut *sigpipe_scope;
        rt::io_abort_posix(&mut poller, &mut stdin, &mut child);
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Closes `c`'s `stdin` write end to send EOF without waiting or closing `stdout`/`stderr`, and
    /// releases `c`'s scoped `SIGPIPE` guard. Safe to call more than once; subsequent non-empty writes
    /// fail with `IoKind.BrokenPipe`.
    pub fn close_stdin(&mut self) {
        rt::io_close_stdin(
            &mut self.win,
            &mut self.poller,
            &mut self.stdin,
            &mut self.sigpipe,
        );
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Disowns the running child without killing or waiting on it, returning `Ok(pid)` with its OS
    /// process ID (or `0` if already reaped or on WASM).
    ///
    /// Closes every parent-side pipe descriptor and poller, releases the scoped `SIGPIPE` guard, and
    /// stops enforcing `cmd.timeout_ns`. On POSIX, `detach` always returns `Ok` and does not call
    /// `waitpid`: once the caller process exits, PID 1 (or the nearest subreaper) adopts and reaps the
    /// child; while the caller remains alive, an exited direct child stays a zombie unless reaped
    /// separately. On Windows, launch with `SpawnOptions.detached = true` so no kill-on-close Job Object
    /// is created for this handle (note the child still inherits any enclosing Job Object the launcher
    /// itself belongs to). For Windows handles spawned with `own_group = true` and `detached = false`,
    /// `detach` clears `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` using a stack-allocated buffer before
    /// touching any pipe or handle; if that call fails, `detach` returns `Err(IoDetachError)` with the
    /// untouched `IoChild` so nothing is leaked or closed.
    pub fn detach(self) -> Result<u32, IoDetachError> {
        let owned: IoChild = self;
        let IoChild {
            guard,
            mut child,
            mut stdin,
            mut poller,
            events: _,
            scratch: _,
            program: _,
            out_bytes: _,
            err_bytes: _,
            win,
            sigpipe,
        } = owned;
        rt::PipeChildGuard::close(guard);
        let mut sigpipe_scope = Scoped::new(sigpipe, rt::io_restore_sigpipe);
        let sigpipe = &mut *sigpipe_scope;
        let pid: u32 = match child.phase {
            ChildPhase::Spawned(pid) => {
                if pid.value > 0 {
                    pid.value as u32
                } else {
                    0
                }
            }
            _ => 0,
        };
        {
            rt::pipe_close_poller_quiet(&mut poller);
            rt::close_write(&mut stdin);
            rt::close_read(&mut stdin);
            rt::close_read(&mut child.out);
            rt::close_read(&mut child.err);
            rt::close_write(&mut child.out);
            rt::close_write(&mut child.err);
            rt::close_actions(&mut child);
        }
        Ok(pid)
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// The OS process ID of `c` while running, or `0` once reaped.
    pub fn pid(&self) -> u32 {
        {
            match self.child.phase {
                ChildPhase::Spawned(pid) => {
                    if pid.value > 0 {
                        pid.value as u32
                    } else {
                        0
                    }
                }
                _ => 0,
            }
        }
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Waits for `c` to exit while keeping `stdin` open (discarding unread captured `stdout`/`stderr`
    /// so the child cannot stall on a full pipe), then closes all pipes, restores the scoped `SIGPIPE`
    /// guard, and returns its [[std.sys.Exit]]. If `cmd.timeout_ns` expires or the calling task scope
    /// is cancelled, kills and reaps `c` before failing (`IoKind.TimedOut` or `EINTR`).
    pub fn wait(self) -> Result<Exit, IoError> {
        let IoChild {
            guard,
            mut child,
            mut stdin,
            mut poller,
            events: _,
            mut scratch,
            program,
            mut out_bytes,
            mut err_bytes,
            win,
            sigpipe,
        } = self;
        rt::PipeChildGuard::close(guard);
        let mut sigpipe_scope = Scoped::new(sigpipe, rt::io_restore_sigpipe);
        let sigpipe = &mut *sigpipe_scope;
        {
            let budget_dl: Option<u64> = rt::pipe_effective_deadline(child.budget, None);
            let outcome: Result<Option<Exit>, IoError> = match 'try_1: {
                Ok(Ok(
                    match rt::io_wait_within_posix(
                        &mut poller,
                        &mut child,
                        &mut out_bytes,
                        &mut err_bytes,
                        &mut scratch,
                        &program,
                        budget_dl,
                        true,
                    ) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    },
                ))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
            rt::pipe_close_poller_quiet(&mut poller);
            rt::close_write(&mut stdin);
            rt::close_read(&mut stdin);
            match outcome {
                Ok(Some(value)) => {
                    let _ = rt::abandon(&mut child);
                    Ok(value)
                }
                Ok(None) => {
                    child.budget.limit_ns = 0;
                    rt::kill_child_phase(&mut child);
                    let _ = rt::abandon(&mut child);
                    if rt::io_scope_cancelled() {
                        return Err(rt::sys::io_of(libc::EINTR, &program));
                    }
                    Err(rt::sys::io(IoKind::TimedOut, &program))
                }
                Err(IoError { kind, path }) => {
                    child.budget.limit_ns = 0;
                    rt::kill_child_phase(&mut child);
                    let _ = rt::abandon(&mut child);
                    Err(rt::sys::io(kind, &path))
                }
            }
        }
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Closes `c`'s `stdin` pipe, drains remaining captured `stdout`/`stderr`, reaps `c`, restores the
    /// scoped `SIGPIPE` guard, and returns its raw [[std.sys.Exit]] without UTF-8 decoding.
    pub fn close_exit(self) -> Result<Exit, IoError> {
        let IoChild {
            guard,
            mut child,
            mut stdin,
            mut poller,
            events: _,
            scratch: _,
            program,
            mut out_bytes,
            mut err_bytes,
            win,
            sigpipe,
        } = self;
        rt::PipeChildGuard::close(guard);
        let mut sigpipe_scope = Scoped::new(sigpipe, rt::io_restore_sigpipe);
        let sigpipe = &mut *sigpipe_scope;
        rt::pipe_close_posix_status(
            &mut child,
            &mut stdin,
            &mut poller,
            &program,
            &mut out_bytes,
            &mut err_bytes,
        )
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Reads once from `c`'s `stderr` pipe, appending raw bytes onto `into` (flushing any bytes
    /// already buffered first). Returns `0` at EOF or when `stderr` was not separately captured (for
    /// example when merged with `Stream.MergeStdout`). Drains any open `stdout` pipe while waiting.
    pub fn read_stderr_some(&mut self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::io_read_stream(
            &mut self.poller,
            &mut self.child,
            &mut self.win,
            &mut self.out_bytes,
            &mut self.err_bytes,
            &mut self.scratch,
            &self.program,
            PipeStream::Stderr,
            into,
            None,
        )
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Reads once from `c`'s `stdout` pipe, appending raw bytes onto `into` (flushing any bytes
    /// already buffered during an earlier write or sibling read first). Returns `0` at EOF or when
    /// `stdout` was not captured. Drains any open `stderr` pipe while waiting to prevent deadlock.
    pub fn read_stdout_some(&mut self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::io_read_stream(
            &mut self.poller,
            &mut self.child,
            &mut self.win,
            &mut self.out_bytes,
            &mut self.err_bytes,
            &mut self.scratch,
            &self.program,
            PipeStream::Stdout,
            into,
            None,
        )
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl IoChild {
    /// Waits up to `timeout_ns` for `c` to exit while keeping `stdin` open and without consuming `c`.
    /// Drains any ready bytes from captured `stdout`/`stderr` pipes into `c`'s internal buffers so a
    /// child writing before exit cannot deadlock (subsequent reads and `close` return those bytes).
    /// Returns `Some(exit)` once exited, or `None` if still running after `timeout_ns` (or if the
    /// calling task scope is cancelled). Fails `IoKind.TimedOut` if `cmd.timeout_ns` expires.
    pub fn wait_within(&mut self, timeout_ns: u64) -> Result<Option<Exit>, IoError> {
        let now: u64 = rt::rt::monotonic_ns();
        let call_dl: Option<u64> = Some(rt::pipe_deadline_from(now, timeout_ns));
        rt::io_wait_within_posix(
            &mut self.poller,
            &mut self.child,
            &mut self.out_bytes,
            &mut self.err_bytes,
            &mut self.scratch,
            &self.program,
            call_dl,
            false,
        )
    }
}
