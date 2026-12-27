//! Translated from `std.sys.ReadPipeChild`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/process/capture/read_pipe.blood
#[cfg(test)]
impl ReadPipeChild {
    /// Immediately closes `c`'s `stdout` pipe, terminates the child (or its process group when
    /// `own_group` was set), and reaps it without hanging.
    pub fn abort(self) {
        let ReadPipeChild {
            mut child,
            stdout,
            program: _,
            eof: _,
            win,
        } = self;
        {
            rt::close_end(stdout);
            child.budget.limit_ns = 0;
            if let ChildPhase::Spawned(pid) = child.phase {
                rt::kill_tree(pid, child.grouped);
            }
            let _ = rt::abandon(&mut child);
        }
    }
}

// std/sys/process/capture/read_pipe.blood
#[cfg(test)]
impl ReadPipeChild {
    /// Closes `c`'s `stdout` read pipe (cancelling and draining any in-flight overlapped read on
    /// Windows), waits for the child to exit, and returns its [[std.sys.Exit]].
    pub fn close(self) -> Result<Exit, IoError> {
        let ReadPipeChild {
            mut child,
            stdout,
            program,
            eof: _,
            win,
        } = self;
        {
            rt::close_end(stdout);
            Ok(rt::abandon(&mut child))
        }
    }
}

// std/sys/process/capture/read_pipe.blood
#[cfg(test)]
impl ReadPipeChild {
    /// Reads once from `c`'s `stdout` pipe, appending raw bytes onto `into`. Returns the number of
    /// bytes appended, or `0` at end of file. Retries `EINTR` on POSIX; does not decode UTF-8.
    pub fn read_some(&mut self, into: &mut Bytes) -> Result<u64, IoError> {
        if self.eof {
            return Ok(0);
        }
        let raw: i32 = rt::raw_of(self.stdout);
        if raw < 0 {
            self.eof = true;
            return Ok(0);
        }
        let fd: Fd = rt::os::from_raw(raw);
        let got: Result<u64, i32> = {
            let tok: BlockToken = rt::rt::enter_blocking(rt::rt::BlockKind::Syscall);
            let end_1__ = {
                // While the pool has no confirmed-running rescue thread (`pool_host_wait_slice_ns`
                // non-zero, re-read every step), wait for readability in those bounded slices, re-running
                // the scheduler handoff between them, before the read itself blocks.
                // While the pool has no confirmed-running rescue thread (`pool_host_wait_slice_ns`
                // non-zero, re-read every step), wait for readability in those bounded slices, re-running
                // the scheduler handoff between them, before the read itself blocks.
                loop {
                    let s: u64 = rt::rt::pool_host_wait_slice_ns();
                    if s == 0 {
                        break;
                    }
                    let mut fds: PollBatch = rt::os::poll_batch(raw, rt::os::POLLIN);
                    let rc: i32 = match rt::raw::os::libc::poll(
                        &mut fds,
                        rt::CNfds::from_u64(1),
                        rt::sys::poll_timeout_ms(Some(s)),
                    ) {
                        Ok(v) => v,
                        Err(Errno { code }) => {
                            if code == libc::EINTR {
                                0
                            } else {
                                1
                            }
                        }
                    };
                    if rc != 0 {
                        break;
                    }
                    rt::rt::pool_block_hint();
                }
                match 'try_3: {
                    Ok(Ok(
                        match rt::bytes::bytes_::read_from_fd(into, fd, rt::sys::READ_SPARE) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => Err(code),
                }
            };
            rt::rt::exit_blocking(tok);
            end_1__
        };
        let _ = rt::os::into_raw(fd);
        match got {
            Ok(n) => {
                if n == 0 {
                    self.eof = true;
                    let end: PipeEnd = self.stdout;
                    self.stdout = PipeEnd::Closed;
                    rt::close_end(end);
                }
                Ok(n)
            }
            Err(code) => Err(rt::sys::io_of(code, &self.program)),
        }
    }
}

// std/sys/read_pipe.blood
#[cfg(test)]
impl ReadPipeChild {
    /// The child's OS process ID, or zero when there is no active child.
    pub fn pid(&self) -> u32 {
        match self.child.phase {
            ChildPhase::Spawned(pid) if pid.value > 0 => pid.value as u32,
            _ => 0,
        }
    }
}

// std/sys/read_pipe.blood
#[cfg(test)]
impl ReadPipeChild {
    /// Like [[std.sys.ReadPipeChild.read_some]], but waits at most `timeout_ns` for stdout.
    /// Zero polls once. A timeout fails with `IoKind.TimedOut`, leaving the buffer unchanged
    /// and the pipe open for the next read. A successful zero-byte read means EOF.
    pub fn read_within(&mut self, into: &mut Bytes, timeout_ns: u64) -> Result<u64, IoError> {
        let now = rt::rt::monotonic_ns();
        let deadline = now.saturating_add(timeout_ns);
        if self.eof {
            return Ok(0);
        }
        let fd = rt::raw_of(self.stdout);
        if fd < 0 {
            self.eof = true;
            return Ok(0);
        }
        let read_n: u64 = rt::read_fd_until(fd, &self.program, into, now, deadline, false)?;
        if read_n == 0 {
            self.eof = true;
            let end = self.stdout;
            self.stdout = PipeEnd::Closed;
            rt::close_end(end);
        }
        Ok(read_n)
    }
}
