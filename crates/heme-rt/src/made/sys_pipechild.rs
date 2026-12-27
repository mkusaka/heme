//! Translated from `std.sys.PipeChild`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture.blood
#[cfg(test)]
impl PipeChild {
    /// Closes `c`'s `stdin` pipe, drains remaining captured `stdout`/`stderr`, and reaps the child.
    pub fn close(self) -> Result<Output, IoError> {
        let PipeChild {
            guard,
            mut child,
            mut stdin,
            nonblock_in: _,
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
        {
            let started: u64 = child.budget.started;
            let status: Exit = rt::pipe_close_posix_status(
                &mut child,
                &mut stdin,
                &mut poller,
                &program,
                &mut out_bytes,
                &mut err_bytes,
            )?;
            let now: u64 = rt::rt::monotonic_ns();
            let elapsed_ms: u64 = if now > started {
                (now - started) / 1000000
            } else {
                0
            };
            Ok(Output {
                status,
                stdout: rt::sys::decode_utf8_lossy(&out_bytes),
                stderr: rt::sys::decode_utf8_lossy(&err_bytes),
                elapsed_ms,
                timed_out: false,
            })
        }
    }
}

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// The OS process ID of `c` while running (`0` otherwise).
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
impl PipeChild {
    /// Immediately closes `c`'s pipes, kills its process group via `kill_tree`, and reaps it cleanly.
    pub fn abort(self) {
        let PipeChild {
            guard,
            mut child,
            mut stdin,
            mut poller,
            win,
            sigpipe,
            ..
        } = self;
        rt::PipeChildGuard::close(guard);
        let mut sigpipe_scope = Scoped::new(sigpipe, rt::io_restore_sigpipe);
        let sigpipe = &mut *sigpipe_scope;
        {
            rt::pipe_close_poller_quiet(&mut poller);
            rt::close_write(&mut stdin);
            rt::close_read(&mut stdin);
            child.budget.limit_ns = 0;
            rt::kill_child_phase(&mut child);
            let _ = rt::abandon(&mut child);
        }
    }
}

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// Streams all of `bytes` into `c`'s `stdin` pipe, interleaving non-blocking drains of any
    /// captured `stdout`/`stderr` pipes whenever `stdin` fills so bidirectional filters never deadlock.
    /// Fails `IoKind.BrokenPipe` on non-empty `bytes` when `stdin` is closed or the child has closed
    /// its read end, without raising `SIGPIPE` on POSIX (while `stdin` stays open, `c` holds a scoped
    /// [[std.sys.SigpipeGuard]]). Empty `bytes` return immediately without writing.
    pub fn write_all(&mut self, bytes: &[u8]) -> Result<(), IoError> {
        if bytes.is_empty() {
            return Ok(());
        }
        let in_fd: i32 = rt::raw_of(self.stdin.write);
        if in_fd < 0 {
            return Err(rt::sys::io(IoKind::BrokenPipe, &self.program));
        }
        {
            if !self.nonblock_in {
                match rt::os::write_raw_all(in_fd, bytes) {
                    Ok(()) => {}
                    Err(Errno { code }) => return Err(rt::sys::io_of(code, &self.program)),
                };
                return Ok(());
            }
            rt::pipe_write_all_nonblock_posix(
                in_fd,
                &mut self.child,
                &mut self.poller,
                &mut self.events,
                &mut self.scratch,
                &self.program,
                &mut self.out_bytes,
                &mut self.err_bytes,
                bytes,
                false,
            )
        }
    }
}

// std/sys/process/capture.blood
#[cfg(test)]
impl PipeChild {
    /// Closes `c`'s `stdin` pipe, drains any captured streams, reaps the child, and returns its raw
    /// [[std.sys.Exit]] without decoding output to UTF-8.
    pub fn close_exit(self) -> Result<Exit, IoError> {
        let PipeChild {
            guard,
            mut child,
            mut stdin,
            nonblock_in: _,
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

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// Closes `c`'s `stdin` write end to signal EOF to the child while keeping any captured
    /// `stdout`/`stderr` pipes open for streaming reads, and releases `c`'s scoped `SIGPIPE` guard.
    /// Safe to call more than once; subsequent non-empty [[std.sys.PipeChild.write_all]] calls fail
    /// with `IoKind.BrokenPipe`.
    pub fn close_stdin(&mut self) {
        rt::io_close_stdin(
            &mut self.win,
            &mut self.poller,
            &mut self.stdin,
            &mut self.sigpipe,
        );
    }
}

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// Reads once from `c`'s captured `stdout` pipe, appending raw bytes onto `into` (flushing any
    /// bytes already buffered during an earlier [[std.sys.PipeChild.write_all]] or stderr wait first).
    /// Returns the number of bytes appended, or `0` at end of file (or when `stdout` was not opened
    /// with `Stream.Capture`). While waiting, any captured `stderr` pipe is drained into `c`'s buffer
    /// so a child writing `stderr` before `stdout` cannot deadlock; bytes read here are not repeated
    /// by [[std.sys.PipeChild.close]]. Retries `EINTR` on POSIX and honors any `Command` timeout with
    /// `IoKind.TimedOut`. Does not decode UTF-8.
    pub fn read_some(&mut self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::pipe_read_stream(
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

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// Reads once from `c`'s captured `stderr` pipe, appending raw bytes onto `into` (flushing any
    /// bytes already buffered during an earlier [[std.sys.PipeChild.write_all]] or stdout wait first).
    /// Returns the number of bytes appended, or `0` at end of file (or when `stderr` was not opened
    /// with `Stream.Capture`). While waiting, any captured `stdout` pipe is drained into `c`'s buffer
    /// so a child writing `stdout` before `stderr` cannot deadlock; bytes read here are not repeated
    /// by [[std.sys.PipeChild.close]]. Retries `EINTR` on POSIX and honors any `Command` timeout with
    /// `IoKind.TimedOut`. Does not decode UTF-8.
    pub fn read_stderr_some(&mut self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::pipe_read_stream(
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

// std/sys/process/capture/pipe_io.blood
#[cfg(test)]
impl PipeChild {
    /// Like [[std.sys.PipeChild.read_some]], but waits at most `timeout_ns` for `stdout` (also bounded
    /// by any `Command` timeout). Zero polls once. A timeout fails with `IoKind.TimedOut`, leaving
    /// `into` unchanged and the child and its pipes open for subsequent reads or writes. A successful
    /// zero-byte read means end of file.
    pub fn read_within(&mut self, into: &mut Bytes, timeout_ns: u64) -> Result<u64, IoError> {
        rt::pipe_read_stream(
            &mut self.poller,
            &mut self.child,
            &mut self.win,
            &mut self.out_bytes,
            &mut self.err_bytes,
            &mut self.scratch,
            &self.program,
            PipeStream::Stdout,
            into,
            Some(timeout_ns),
        )
    }
}
